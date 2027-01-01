//! Publication to everyone: a release, a Pages site, a static website, a blog, a social network,
//! a public document store, an evidence archive and content-addressed storage. A plan reaches a
//! publication only through its own class D action, guarded like a release (ADR 0015), and a
//! binding of one of these connectors names no recipients: only the `target` it writes to. A
//! connector that sends private messages cannot publish, and none of these can send privately.
//!
//! What is published is the plan's synthetic document, referred to by id, with the plan, its
//! digest and the cycle: the content itself is the host's, and a public page never carries a
//! private one (ADR 0013).

use crate::descriptor::{Capability, Descriptor, Direction, Field, Limits, Runtime, FOREVER};
use crate::generated;
use crate::notice::{Notice, FILE_SKIPPED};
use crate::transport::{http_delivery, Request, Transport};
use crate::{
    sha256_hex, Command, ConnectorError, Delivery, Grant, Order, Outbound, Part, CONTRACT_VERSION,
};
use serde_json::json;

pub(crate) const fn publishes(
    id: &'static str,
    aliases: &'static [&'static str],
    settings: &'static [Field],
    idempotency_window: Option<i64>,
) -> Descriptor {
    Descriptor {
        id,
        contract: CONTRACT_VERSION,
        config_version: 1,
        direction: Direction::Outbound,
        role: "public-disclosure",
        capabilities: &[Capability::Execute("simulated_publish")],
        runtimes: &[Runtime::Host],
        aliases,
        limits: Limits {
            max_body_bytes: 64 * 1024,
            per_minute: 6,
            attempts: 3,
        },
        settings,
        proof: None,
        channels: false,
        idempotency_window,
        public: true,
        awaits: &[],
        verified_live: None,
    }
}

pub const GITHUB_RELEASE: Descriptor = publishes(
    "github-release",
    &["github-release-publication", "vydani-na-githubu"],
    generated::GITHUB_RELEASE,
    Some(FOREVER),
);
pub const PAGES: Descriptor = publishes(
    "pages-publication",
    &["github-pages-publication", "zverejneni-github-pages"],
    generated::PAGES_PUBLICATION,
    Some(FOREVER),
);
pub const STATIC_WEBSITE: Descriptor = publishes(
    "static-website",
    &["static-website-publication", "zverejneni-webove-stranky"],
    generated::STATIC_WEBSITE,
    Some(FOREVER),
);
pub const BLOG: Descriptor = publishes(
    "blog-post",
    &["blog-post-publication", "clanek-na-blogu"],
    generated::BLOG_POST,
    None,
);
/// Mastodon keeps an `Idempotency-Key` for an hour.
pub const SOCIAL: Descriptor = publishes(
    "social-post",
    &["prispevek-na-socialni-siti", "social-media-post"],
    generated::SOCIAL_POST,
    Some(3600),
);
pub const PUBLIC_DOCUMENT: Descriptor = publishes(
    "public-document",
    &["public-document-release", "zverejneni-dokumentu"],
    generated::PUBLIC_DOCUMENT,
    Some(FOREVER),
);
pub const EVIDENCE_ARCHIVE: Descriptor = publishes(
    "public-evidence-archive",
    &["verejny-archiv-dukazu"],
    generated::PUBLIC_EVIDENCE_ARCHIVE,
    None,
);
pub const CONTENT_ADDRESSED: Descriptor = publishes(
    "content-addressed-storage",
    &["obsahove-adresovane-uloziste"],
    generated::CONTENT_ADDRESSED_STORAGE,
    Some(FOREVER),
);

/// The most a social post may say.
pub const POST_CHARACTERS: usize = 500;

/// How each provider wants the publication.
#[derive(Debug, Clone, Copy)]
pub enum Format {
    /// Create a release named by a tag; a second create of the tag is refused with 422, which
    /// means the first one stands.
    Release,
    /// Put a file into the site's repository.
    PagesFile,
    /// Put a page.
    Page,
    /// Post a Micropub entry.
    Blog,
    /// Post a public status, at most [`POST_CHARACTERS`].
    Social,
    /// Put the document's record.
    Document,
    /// Deposit a record.
    Archive,
    /// Add the bytes; the store answers with the digest of what it holds.
    Content,
}

pub struct Publication {
    pub descriptor: &'static Descriptor,
    pub format: Format,
}

pub static GITHUB_RELEASE_PUBLISHER: Publication = Publication {
    descriptor: &GITHUB_RELEASE,
    format: Format::Release,
};
pub static PAGES_PUBLISHER: Publication = Publication {
    descriptor: &PAGES,
    format: Format::PagesFile,
};
pub static STATIC_WEBSITE_PUBLISHER: Publication = Publication {
    descriptor: &STATIC_WEBSITE,
    format: Format::Page,
};
pub static BLOG_PUBLISHER: Publication = Publication {
    descriptor: &BLOG,
    format: Format::Blog,
};
pub static SOCIAL_PUBLISHER: Publication = Publication {
    descriptor: &SOCIAL,
    format: Format::Social,
};
pub static PUBLIC_DOCUMENT_PUBLISHER: Publication = Publication {
    descriptor: &PUBLIC_DOCUMENT,
    format: Format::Document,
};
pub static EVIDENCE_ARCHIVE_PUBLISHER: Publication = Publication {
    descriptor: &EVIDENCE_ARCHIVE,
    format: Format::Archive,
};
pub static CONTENT_ADDRESSED_PUBLISHER: Publication = Publication {
    descriptor: &CONTENT_ADDRESSED,
    format: Format::Content,
};

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The tag a release of this effect carries.
pub fn tag(order: &Order) -> String {
    format!(
        "gf-{}-c{}-{}",
        order.plan.id,
        order.intent.cycle,
        &order.intent.effect_id[..12.min(order.intent.effect_id.len())]
    )
}

impl Outbound for Publication {
    fn notice(&self) -> Option<Notice> {
        match self.format {
            // Each is a request to an account, not a file somebody could keep.
            Format::Release | Format::PagesFile | Format::Social => None,
            Format::Page | Format::Blog | Format::Document | Format::Archive | Format::Content => {
                Some(Notice {
                    means: "file",
                    carrier: "file",
                    skipped: FILE_SKIPPED,
                })
            }
        }
    }

    fn prepare(&self, order: &Order) -> Result<Command, ConnectorError> {
        let (d, i, plan) = (self.descriptor, order.intent, order.plan);
        let doc_id = i.document.as_deref().ok_or_else(|| {
            ConnectorError::validation(format!("{} names no document", i.effect_id))
        })?;
        let doc = plan
            .documents
            .iter()
            .find(|x| x.id == doc_id)
            .ok_or_else(|| {
                ConnectorError::validation(format!("no document {doc_id} in the plan"))
            })?;
        let digest = &order.trace.plan_digest;
        let text = format!(
            "{} (synthetic document {}, plan {} at {digest}, cycle {}).",
            doc.label, doc.id, plan.id, i.cycle
        );
        let json_body =
            |v: serde_json::Value| serde_json::to_vec(&v).expect("a JSON object serializes");
        let (method, content_type, body) = match self.format {
            Format::Release => (
                "POST",
                "application/json",
                json_body(json!({"tag_name": tag(order), "name": doc.label, "body": text})),
            ),
            Format::PagesFile => (
                "PUT",
                "application/json",
                json_body(
                    json!({"path": format!("gf/{}.md", doc.id), "message": format!("publish {}", doc.id), "content": format!("# {}\n\n{text}\n", doc.label)}),
                ),
            ),
            Format::Page => (
                "PUT",
                "text/html",
                format!(
                    "<!DOCTYPE html><title>{}</title><p>{}</p>",
                    escape(&doc.label),
                    escape(&text)
                )
                .into_bytes(),
            ),
            Format::Blog => (
                "POST",
                "application/json",
                json_body(
                    json!({"type": ["h-entry"], "properties": {"name": [doc.label], "content": [text]}}),
                ),
            ),
            // A plan does not bound a document's label, so a post can be too long; it is refused,
            // never cut.
            Format::Social if text.chars().count() > POST_CHARACTERS => {
                return Err(ConnectorError::validation(format!(
                    "the post is longer than {POST_CHARACTERS} characters"
                )))
            }
            Format::Social => (
                "POST",
                "application/json",
                json_body(json!({"status": text, "visibility": "public"})),
            ),
            Format::Document => (
                "PUT",
                "application/json",
                json_body(json!({"document": doc.id, "label": doc.label, "text": text})),
            ),
            Format::Archive => (
                "POST",
                "application/json",
                json_body(
                    json!({"metadata": {"title": doc.label, "description": text, "upload_type": "publication"}}),
                ),
            ),
            Format::Content => ("POST", "text/plain", text.clone().into_bytes()),
        };
        let headers = vec![
            ("content-type".to_string(), content_type.to_string()),
            ("idempotency-key".to_string(), i.effect_id.clone()),
        ];
        let command_digest = sha256_hex(&json_body(json!([
            i.effect_id,
            i.kind,
            doc.id,
            sha256_hex(&body)
        ])));
        let request = Request {
            method,
            target: order.binding.settings["target"].clone(),
            headers,
            body,
        };
        Ok(Command {
            effect_id: i.effect_id.clone(),
            connector: d.id.into(),
            kind: i.kind.clone(),
            recipients: vec![],
            purpose: i.reason.clone(),
            idempotency_key: i.effect_id.clone(),
            parts: vec![Part {
                recipient: "public".into(),
                request,
            }],
            digest: command_digest,
        })
    }

    fn send(&self, grant: &Grant, command: &Command, transport: &mut dyn Transport) -> Delivery {
        let request = &command.parts[grant.part()].request;
        let answer = transport.send(request);
        match (self.format, &answer) {
            // The tag exists: an earlier send of this very effect created it.
            (Format::Release, Ok(r))
                if r.status == 422
                    && String::from_utf8_lossy(&r.body).contains("\"already_exists\"") =>
            {
                Delivery::Confirmed { reference: None }
            }
            // The store says what it holds; other bytes than these are not this publication.
            (Format::Content, Ok(r)) if (200..300).contains(&r.status) => {
                let ours = sha256_hex(&request.body);
                match r.headers.get("x-content-sha256") {
                    Some(theirs) if *theirs == ours => Delivery::Confirmed {
                        reference: Some(format!("sha256:{ours}")),
                    },
                    Some(_) => Delivery::Failed {
                        error: ConnectorError::Permanent {
                            why: "the store holds other content than was sent".into(),
                        },
                    },
                    None => Delivery::Unknown {
                        why: "the store did not say what it holds".into(),
                    },
                }
            }
            _ => http_delivery(answer),
        }
    }
}
