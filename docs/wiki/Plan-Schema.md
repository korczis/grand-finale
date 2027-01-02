# Plan Schema: the fields of grand-finale.plan/v1, their bounds and the validator's codes

A plan is one JSON document, `grand-finale.plan/v1`. The editor, the command line, the runtime,
the WASM build and the site all read this one model. Every type refuses unknown fields
(`deny_unknown_fields`), because a field that is read by nobody would still be signed. This page is
written from `crates/gf-model/src/plan.rs` and
`crates/gf-model/src/validate.rs`.

> **Source.** `crates/gf-model/src/plan.rs`. A generated JSON
> Schema is not written yet: the types derive `schemars::JsonSchema` behind the crate feature
> `schema`, but no generator emits a schema file (proposed).
> The reader's version: [What you declare, what is inferred and what the runtime enforces](https://ifever.dev/en/architecture/plan-model/) in Mechanisms and principles.

## Status

| Part | Status |
|---|---|
| Parsing, validation, S1, digest, authorization check | implemented |
| Channels, documents and effects | simulated (`carrier` must be `simulated`, documents must be synthetic) |
| Semantics 2: duress replies, corroborated stand-downs, pinned documents, revocation (ADR 0019) | simulated; no published plan uses it yet |
| Reauthorization rules for riskier changes (cooling-off, second channel, notice) | proposed (ADR 0006) |

## Top level

| Field | Type | Meaning |
|---|---|---|
| `schema` | string | Always `grand-finale.plan/v1`. |
| `id` | id | Stable plan id. |
| `revision` | integer | From 1; every authorized change increments it. |
| `parent_digest` | string, optional | Digest of the authorized revision this one replaces. |
| `semantics` | integer, optional | `1` (as when it is absent) or `2`. Every field below marked **s2** needs `2`. |
| `revocation` | string, optional, **s2** | `required`: a friend's or a coordinator's word counts only under revocation data that covers it ([[Evidence and Trust]]). |
| `title` | string | 1 to 200 bytes. |
| `principal` | object | `label` and `verifier` (a verifier with role `principal`). |
| `verifiers` | array | Every key that may sign anything in the plan; at most 32. |
| `channels` | array | Response carriers. |
| `recipients` | array | `id`, `label`. |
| `documents` | array | `id`, `label`, `synthetic` (must be `true`), and `manifest_digest` (**s2**, optional): `sha256:` of the synthetic content it stands for. |
| `policies` | array | Rhai modules: `id`, `language` (`rhai`), `version`, `source` (at most 16 KiB). |
| `nodes` | array | At most 64. |
| `edges` | array | At most 128; `from`, `to`, `on` (the outcome of `from` that takes the edge). |
| `authorization` | object, optional | `verifier`, `digest`, `signature`. Without it the runtime pauses. |

An **id** matches `^[a-z][a-z0-9._-]{0,63}$`. Ids are unique across every collection, and `input`
is reserved (AlgoGlyph's planner uses it). A plan file is at most 256 KiB.

**Verifier:** `id`, `label`, `role` (`principal`, `friend`, `coordinator`), `algorithm` and
`public_key`, encoded as the algorithm requires. `ed25519` (32 bytes, lowercase hex) signs every
statement. A response key only answers challenges: `webauthn-es256` or `webauthn-ed25519` (a
passkey, which also has `credential_id`), `eip191` (an Ethereum address) or `ssh-ed25519`. Two
verifiers may not share a key.

**Channel:** `id`, `label`, `kind` (`email`, `sms`, `git`, `social`, `chain`, `page`), `proof`
(`code`, `signature`, `webauthn`, `eip191` or `git_commit`), `carrier` (`simulated`; anything else is
the error `live_carrier`), and optionally `verifier` (the response key that answers here; the
principal's own key when absent) and `relying_party {id, origins}` for a passkey.

**Node:** `id`, `label` (1 to 200 bytes), `spec` (tagged by `type`) and optional `ui: {x, y}`.

## Node specs

Spans are written `<n>d`, `<n>h`, `<n>m` or combinations in that order (`14d`, `36h`, `90m`,
`8d6h`). Instants are `YYYY-MM-DDTHH:MM:SSZ` only.

| `type` | Fields | Bounds the validator enforces |
|---|---|---|
| `schedule` | `every`, `first` | `every` 1d to 365d; exactly one schedule per plan; no edge may enter it. |
| `challenge` | `channels`, `purpose` | At least one declared channel; `purpose` is an id such as `liveness`. |
| `window` | `challenge`, `duration`, `required_confirmations`, `min_healthy_channels`, `duress`? (**s2**) | `duration` 1h to 90d; `challenge` names a challenge node; `required_confirmations` 1 to 3, and no more than the challenge has distinct channels; `min_healthy_channels` 1 to the challenge's channel count; with `duress` the challenge has a channel that signs. |
| `branch` | `call: {policy, function}`, `routes` | 1 to 8 routes, unique ids, none named `unknown`; the policy exists. |
| `attestation` | `friends`, `duration`, `grace`?, `min_grace`, `max_grace`, `contact_threshold` | Spans 1h to 30d with `min_grace <= duration <= max_grace`; friends are verifiers with role `friend`; `contact_threshold` 1 to the friend count. |
| `quorum` | `attestation`, `threshold`, `raise`? | `attestation` names an attestation node; `threshold` 1 to its friend count. |
| `action` | `effect`, `coordination`, `hold`, `stand_down`? (**s2**) | `hold` 1h to 30d, for a safety notice 0 to 1h; `coordination.ack_window` 1h to 7d; `rounds` 1 to 5; `threshold` 1 to the coordinator count; coordinators are distinct verifiers with role `coordinator`. |
| `pause` | `reason` | 1 to 200 bytes. |
| `complete` | `result` | `confirmed` or `missed`. |

**Effects** (tagged by `type`): `simulated_release {document, recipients}`,
`simulated_notify {recipients, message}` (message 1 to 200 bytes), `simulated_publish {document}`,
which has no recipients because it is for everyone, and `safety_notice {recipients, reason}`, where
`reason` is `sos`, `contact_lost` or `duress` (**s2**) and the text is derived from it. Every recipient and document
must be declared.

Three more act on a `resource`, which the plan names by an id of its own (`^[a-z][a-z0-9._-]{0,63}$`;
a connector's binding says which account or repository it is), and each states its `purpose` (1 to
200 bytes): `grant_access {resource, recipients, access, purpose}` with `access` `read`, `write` or
`admin`, `transfer_ownership {resource, recipients, purpose}`, and
`change_state {resource, change, purpose}`, whose one `change` is `make_public` and which has no
recipients. They are simulated like the others, and guarded by S1 like a release.

**Stand-down (s2):** `{type: plain}`, as when it is absent, or
`{type: corroborated, friends, threshold}`, which only an action after a duress reply declares:
distinct verifiers with role `friend`, and a `threshold` from 1 to their count.

**Coordination:** `coordinators`, `threshold`, `ack_window`, `rounds`. A threshold of half the
coordinators or less is the warning `minority_threshold`: two disjoint groups could both proceed.

## Edges and outcomes

Every non-terminal node must have an edge for each outcome it can produce (the table is on
[[WASM and Browser Editor]]), with two exceptions: an `unknown` outcome without an edge is
routed to a safe pause and listed in `inferred.implicit_pauses`, and an `sos` without an edge is
recorded when it comes (`evidence.ignored.sos_not_routed`) and changes nothing. The graph must be acyclic; the validator orders
it with AlgoGlyph's implementation of Kahn's algorithm ([Kahn, 1962](#ref-kahn-1962); `algoglyph-kernels`, `workflow::planner::topo_order`).

**S1.** Every path from the schedule to any effect but a safety notice passes a `window`
by `elapsed` and a `quorum` by `met`, and takes no `unknown` edge (`unsafe_path`) and no `sos` edge
(`class_boundary`).

**S1a.** A safety notice tells named people that help may be needed, and discloses nothing else, so
it needs no quorum. Every path to an SOS notice leaves a `window` by `sos`; every path to a
lost-contact notice leaves one by `elapsed` and takes no `sos` edge. Neither takes an `unknown` edge
(`unsafe_notice_path`).

**S1b (semantics 2).** What may follow a duress reply is a list. A duress notice leaves a `window` by
`duress` and takes no `sos` and no `unknown` edge. A `simulated_release` or `simulated_notify` also passes a
`quorum` by `met` after that, on every route to the quorum; one met before the reply does not count. Every other effect is refused there (`class_boundary`, or `unsafe_notice_path` for
another notice), so an effect added later is refused until somebody puts it on the list.

## The report

`grand-finale validate` and the WASM `validate` operation return:

| Field | Meaning |
|---|---|
| `ok` | No errors. |
| `digest` | The plan digest. |
| `authorization` | `{"state": "valid"}`, `{"state": "missing"}` or `{"state": "invalid", "reason": ...}`. |
| `errors`, `warnings` | Lists of `{code, path, message}`. |
| `inferred.capabilities` | What the plan's nodes need, matched against the adapter registry. |
| `inferred.implicit_pauses` | Outcomes without an edge that pause. |
| `inferred.order` | The evaluation order. |
| `inferred.action_paths` | Distinct schedule-to-action paths. |
| `inferred.routes` | The routes S1 is decided on, written as a question another implementation can answer; none for a plan with a cycle, a dangling edge or no single schedule. |
| `inferred.unreachable` | Nodes not reachable from the schedule. |
| `inferred.soonest` | For each action of a valid plan, the least time from a due check-in to its effect and the route that takes it. A lower bound, never a forecast. |
| `inferred.waits` | The plan's edges with the least time along each, in seconds: the graph `inferred.soonest` is found in, in the form AlgoGlyph's tools read. |

### Error codes

`too_large`, `malformed_json`, `schema` (a field the type does not know, or a wrong type),
`schema_version`, `bad_id`, `reserved_id`, `duplicate_id`, `bad_revision`, `bad_label`,
`too_many_nodes`, `too_many_edges`, `too_many_verifiers`, `bad_principal`, `bad_algorithm`,
`bad_public_key`, `shared_key`, `live_carrier`, `real_document`, `bad_language`,
`policy_too_large`, `schedule_count`, `span_bounds`, `bad_span`, `bad_instant`,
`unknown_policy`, `no_channels`, `duplicate_channel`, `unknown_channel`, `bad_purpose`, `bad_health_threshold`,
`bad_reference`, `missing_reference`, `shared_challenge`, `window_delayed`, `bad_confirmations`, `bad_routes`, `bad_route`, `grace_bounds`, `no_friends`,
`not_a_friend`, `bad_contact_threshold`, `bad_threshold`, `unknown_document`, `bad_message`,
`bad_resource`, `bad_effect_purpose`,
`no_recipients`, `many_successors`, `unknown_recipient`, `bad_coordinator`, `bad_rounds`, `bad_reason`,
`dangling_edge`, `bad_outcome`, `duplicate_outcome`, `edge_into_schedule`,
`unhandled_outcome`, `cycle`, `unsafe_path`, `unsafe_notice_path`, `class_boundary`.

A channel that takes a proof made with the person's own key
([ADR 0020](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0020-a-response-proves-itself-with-the-persons-own-key.md))
adds these:

| Code | Refused because |
|---|---|
| `bad_channel_verifier` | the verifier a channel names does not have the role `principal` |
| `code_channel_names_verifier` | a code needs no key, so a code channel names no verifier |
| `proof_kind_mismatch` | this kind of channel does not carry this kind of proof |
| `proof_key_mismatch` | the verifier's algorithm cannot make the proof the channel asks for |
| `response_key_role` | a passkey, an address or an SSH key only answers challenges, so its role is `principal` |
| `principal_key_not_ed25519` | the principal's own key, which signs revisions and stand-downs, is not Ed25519 |
| `no_credential_id` | a passkey does not name its credential |
| `bad_credential_id` | the credential id is not base64url without padding, 16 to 1023 bytes |
| `credential_id_not_passkey` | a verifier that is no passkey has a credential id |
| `no_relying_party` | a passkey channel names no relying party |
| `relying_party_not_passkey` | a channel that is no passkey channel names a relying party |
| `bad_rp_id` | the relying party's id is not a domain name in lowercase |
| `bad_origins` | the relying party has no origin, or too many |
| `bad_origin` | an origin is not `https` (or `http` on localhost), or its host is not under the relying party's id |

Semantics 2 ([ADR 0019](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0019-defensive-scenarios-semantics-v2.md))
adds these:

| Code | Refused because |
|---|---|
| `bad_semantics` | `semantics` is neither 1 nor 2 |
| `needs_semantics_2` | a plan under semantics 1 uses a field of semantics 2 |
| `needs_parent_digest` | a revision after 1 does not name the digest it replaces |
| `bad_manifest_digest` | the digest is not `sha256:` and 64 lowercase hex digits |
| `needs_manifest_digest` | a released document does not pin its content |
| `needs_publication` | the effect makes something public, and the policy that would allow it is not built |
| `duress_needs_signature_channel` | a window takes a duress reply, but its challenge has no channel that signs |
| `challenge_after_duress` | the person would be asked again on the way after a duress reply |
| `duress_shares_friends` | a reply and a duress reply lead to one attestation, and what it asks would tell them apart |
| `duress_needs_fresh_attestation` | the quorum after a duress reply counts friends who were asked before it, so it is never met |
| `mixed_duress_path` | one action is reached both after a duress reply and without one |
| `bad_stand_down` | a listed person is not a distinct friend, or the threshold does not fit the list |
| `needs_corroborated_stand_down` | an action after a duress reply does not say which friends confirm a stand-down |
| `corroborated_off_duress` | an action on silence asks friends to confirm a stand-down |
| `contact_below_corroboration` | fewer friends could end the track by a contact than a stand-down needs |
| `no_signed_stand_down` | some path to a guarded effect asks the person on no channel where their own key signs |

`validate_revision(prev, next)` judges whether one revision may replace another. The host asks it before
it accepts the revision; no command or tool calls it yet.

| Code | Refused because |
|---|---|
| `revision_other_plan` | the plan id differs |
| `revision_parent_mismatch` | `parent_digest` is not the digest of the replaced revision |
| `revision_not_next` | the number is not the next one |
| `semantics_downgrade` | the revision goes back to an older semantics |
| `revision_not_signed_by_parent` | the principal's key of the replaced revision did not sign it |

### Warning codes

`no_parent` (a revision after 1 without `parent_digest`), `minority_threshold`, `window_fills_the_period` (the window
and the hour its channel reports may take leave no time before the next cycle, which is then skipped),
`weaker_quorum` (a quorum
that failed is asked again for fewer friends on the way to an action), `unreachable`,
`single_stop_channel` (under semantics 2 silence can hand something over, and only one channel of the challenge
takes the signature that stops it: while that channel is down the silence is unknown and the plan pauses),
`reference_not_passed` (a route leads to a window or a quorum without its challenge or attestation),
`unauthorized` (the runtime pauses an unauthorized revision).

## Digest and authorization

GF-CJ1 is the canonical form of [RFC 8785](#ref-rfc-8785) restricted to integers, so that one plan has one sequence of
bytes. The digest is `sha256:` over GF-CJ1 of the plan with `authorization` removed and each node's
`ui` removed. The principal authorizes a revision by signing
`{"type":"gf.plan/v1","plan":<id>,"revision":<n>,"digest":<digest>}` with Ed25519. The
authorization is invalid when its digest is stale, when a verifier other than the principal
signed it, or when the signature does not verify.

## Another version of the format

The field `schema` names the version. The validator reads `grand-finale.plan/v1` and refuses any
other with `schema_version`. It never guesses.

- **Within v1 the format only grows.** A new field is optional and stays out of the JSON when it is
  not set, so an earlier export keeps its digest and its signature. No field, node kind, outcome or
  allowed value is removed or renamed.
- **A new check that refuses a plan v1 accepted before needs a safety reason**, written in its
  issue. The finding names the step it stands on.
- **Any other change is a new version.** Its own ADR says why, and its migration is tested on every
  plan in `fixtures/plans/`. A migrated plan has another digest, so its principal authorizes it
  again.

Two tests in `crates/gf-engine/tests/` hold this: `every_fixture_plan_keeps_its_digest` pins the
digest of every published plan, and `a_refused_plan_plans_nothing_when_evaluate_is_called_directly`
breaks those plans and calls `evaluate` with them directly. A plan without an edge for the `unknown`
or `sos` outcome stays valid, and the test says so for each such edge; every other break is refused.

## Example

The edges of the reference plan `fixtures/plans/journalist.plan.json`:

```json
{"from":"schedule","to":"challenge","on":"due"}
{"from":"challenge","to":"window","on":"issued"}
{"from":"challenge","to":"review","on":"unknown"}
{"from":"window","to":"confirmed","on":"confirmed"}
{"from":"window","to":"policy","on":"elapsed"}
{"from":"window","to":"review","on":"unknown"}
{"from":"policy","to":"friends","on":"escalate"}
{"from":"policy","to":"missed","on":"recheck"}
{"from":"policy","to":"review","on":"review"}
{"from":"policy","to":"review","on":"unknown"}
{"from":"friends","to":"confirmed","on":"contact"}
{"from":"friends","to":"quorum","on":"collected"}
{"from":"friends","to":"review","on":"unknown"}
{"from":"quorum","to":"release","on":"met"}
{"from":"quorum","to":"review","on":"unmet"}
{"from":"quorum","to":"review","on":"unknown"}
```

and two of its nodes:

```json
{"id":"window","label":"7-day answer window","spec":{"type":"window","challenge":"challenge","duration":"7d","required_confirmations":1,"min_healthy_channels":2}}
{"id":"release","label":"Release synthetic dossier","spec":{"type":"action","effect":{"type":"simulated_release","document":"doc.dossier","recipients":["rcpt.editor","rcpt.lawyer"]},"coordination":{"coordinators":["coord.a","coord.b","coord.c"],"threshold":2,"ack_window":"1d","rounds":2},"hold":"24h"}}
```

`cargo xtask gen` fills the fixture's policy sources from `fixtures/policies/*.rhai`, its public
keys from the test keys, derives the `journalist-cautious` variant and signs both plans.

## Limits

- **S1 is about paths, not about sense.** It proves that no route reaches a release, a notification or a
  publication without a verified window and a met quorum; a safety notice needs the window only
  (S1a). A plan with a one-hour window and one friend passes it.
- **Semantics 2 is not in the editor.** A plan that uses it can be written as JSON, validated and
  simulated. No fixture, template or page shows one yet.
- **The digest covers the plan, not its surroundings.** What an address or a document id refers to
  can change without changing the digest.
- **Bounds are chosen, not derived.** The limits on time and size are decisions of this version.

## References

<!-- gf:references:begin: written by cargo xtask gen from registry/references.toml -->

- <a id="ref-kahn-1962"></a>**Kahn, 1962.** A. B. Kahn. *Topological sorting of large networks*. Communications of the ACM 5(11), 558-562, 1962. <https://doi.org/10.1145/368996.369025>
- <a id="ref-rfc-8785"></a>**RFC 8785.** A. Rundgren, B. Jordan, S. Erdtman. *JSON Canonicalization Scheme (JCS)*. RFC 8785, 2020. <https://www.rfc-editor.org/rfc/rfc8785>

<!-- gf:references:end -->

## Related

[[Glossary]] · [[Cycle Evaluation]] · [[Rhai Policy Sandbox]] ·
[ADR 0006](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0006-plan-model-and-authorization.md) ·
[Only an authorized plan revision runs](https://ifever.dev/en/rules/authorized-revision/)
