# Threat Model: each threat with the engine's answer, its rule id and its test, and the known limits

This page lists, for each threat the engine addresses, the mechanism, the rule id it leaves in
the trace and the fixture or test that proves it, then the limits nothing in the code addresses.
**Nothing here is deployed:** every carrier is simulated, every document is synthetic, and the
defences below are proven in simulation and tests only. The mechanism, not its secrecy, carries the
defence: the design is open, as [Saltzer and Schroeder, 1975](#ref-saltzer-1975) ask.

> **Source.** `crates/gf-model`, `crates/gf-engine`, the fixtures, and ADRs 0007 to 0009 under
> `.ai/repo/adrs/`.
> The reader's version: [Threat model and privacy](https://ifever.dev/en/architecture/threat-model/) in Mechanisms and principles.

## Status

| Defence | Status |
|---|---|
| Binding, signature verification, replay and forgery rejection | implemented |
| Verified silence and `unknown` on outages | implemented |
| Policy sandbox | implemented |
| Node agreement against stale views and partitions | simulated |
| Protection against the operator (threshold custody) | proposed |

## Assets

- The principal's decisions and the conditions under which each effect may run.
- Release material (today only synthetic document ids).
- The identities of friends, recipients and, in sensitive plans, sources.
- The timing and existence of the plan itself (metadata).

## Threats and how the engine answers

| Threat | Answer | Rule id or code | Proven by |
|---|---|---|---|
| Automated activity mistaken for life (commits, scheduled posts, chain transactions) | Activity never confirms; it is recorded and passed to policies only as a count | `evidence.ignored.activity_is_not_confirmation` | `automated-activity` |
| A mail scanner or preview bot fetching the challenge link | Rejected; a link fetch carries no code | `evidence.rejected.automated_link_fetch` | `automated-activity` |
| A replayed response from an earlier cycle | Bound to cycle and nonce; an identical entry counts once | `evidence.rejected.wrong_cycle`, `evidence.duplicate` | `forged-and-replayed` |
| A forged response (wrong key, guessed code, wrong nonce) | Strict verification of the bound statement | `evidence.rejected.signature_mismatch`, `.bad_code`, `.wrong_nonce` | `forged-and-replayed` |
| Forged or unregistered attestations | Friends are registered keys; each statement is bound to plan digest and cycle | `evidence.rejected.not_registered_friend`, `.signature_mismatch` | `forged-attestations` |
| A friend who changes their answer | Counted as an abstention and flagged; the quorum becomes unknown | `attestation.conflicting`, `quorum.conflict` | `conflicting-attestations` |
| A provider outage that looks like silence | Silence counts only on channels verified healthy and complete for the whole window | `window.unknown_observation` | `channel-outage` |
| A monitor that promises the whole window and then dies | A health report counts only up to the moment it was received; the window waits one hour for a true one, then it is unknown | `window.unknown_observation` | `a_report_vouches_for_no_moment_after_it_was_received` |
| An outage in the window that is reported only later | The channel stops counting; with too few left the cycle pauses at any moment before the effect | `pause.silence_withdrawn` | `contact-outage` / `outage-said-late` |
| A sender lying about time | The host assigns receive time and position; non-monotonic entries are refused | `evidence.rejected.non_monotonic` | `non_monotonic_and_misnumbered_entries_are_refused` |
| Malformed input | Recorded, never interpreted | `evidence.rejected.malformed` | `malformed-and-duplicates` |
| A partitioned or stale coordinator | Acknowledgments bind the evidence position; a mismatch fails the round | `coordination.disagreement` | `partition-recovery` |
| Coordinators that never agree | Rounds run out and the action pauses | `coordination.pause` | `no-agreement` |
| A tampered plan or a stale signature | The digest covers everything except layout; the runtime pauses | `plan.unauthorized` | `unauthorized_or_stale_revisions_pause` |
| An unsafe graph | Refused by S1 and S1a; caught again by R1 at runtime | `unsafe_path`, `unsafe_notice_path`, `class_boundary`; `invariant.r1`, `invariant.r1a`, `invariant.class_boundary` | `static_invariant_s1_refuses_unsafe_graphs`, `runtime_invariant_r1_holds_even_if_validation_is_bypassed` |
| A malicious or buggy policy | No host function, bounded operations and sizes, answers checked against bounds; failure is `unknown` | `rhai.` rule ids | `policies_only_propose_and_the_host_enforces_bounds` |
| Random noise in the log | No release without the full path | none | property test `no_release_without_the_full_path` |

## Limits

- **The operator.** Every quorum and agreement check runs inside software an operator runs. An
  operator who holds plaintext and a credential that can publish can skip them; today the logical
  quorum is advisory against the operator (ADR 0009). The proposed answer, threshold custody, is
  not built. It would split the release key so that no one holder has it ([Shamir, 1979](#ref-shamir-1979)).
- **Code channels do not authenticate.** On e-mail and SMS the confirmation code is derived from
  the challenge statement the challenge delivers. It distinguishes a deliberate reply from a
  link fetch or activity; it does not prove who typed it. A signature channel proves the
  principal's own key, and a passkey, EIP-191 or signed-commit channel proves the response key it
  names.
- **Channel health is taken on trust.** A health report carries no signature. Whoever can write to the
  log can report a dead channel as healthy.
- **One coordinator can stop a plan.** A signed `hold` in every round pauses it, if it comes before that
  round has agreed; afterwards, in the hold before the effect, it stops nothing. The design prefers no
  effect to a wrong one.
- **Test keys are public.** Fixtures and the browser sign with keys anyone can derive from
  `SHA-256("grand-finale/test-key/v1:" + verifier_id)`. They are valid against no service and
  must never protect anything real.
- **Coercion.** The engine does not detect it. Under semantics 2 a person can agree a reply for duress
  beforehand ([[Evidence and Trust]]), but whoever reads that signed reply together with the plan can tell it from a
  confirmation. A principal forced to confirm, or k friends or share holders coerced together,
  defeat the plan. Grand Finale never promises that a plan cannot be bypassed, compromised or
  coerced (rule `project.publication-safety`).
- **Late duress replies.** Whoever holds the key for duress can answer several old cycles at once. Each of
  them gives one notice, so there are never more notices than cycles.
- **Lying coordinators** (Byzantine, [Lamport et al., 1982](#ref-lamport-1982)) are bounded only by a threshold above half; the validator
  warns at half or less.
- **Key custody and rotation** of friends and nodes are open (ADR 0008). A key can be revoked under semantics 2,
  but there is no way to replace the principal's own (I0424).

## Privacy

- **Metadata leaks even when content is encrypted.** Challenge timing, escalation and public
  coordination reveal patterns (ADR 0008). A chain carrier makes response timing public (the
  inert adapter `channel.chain` says so).
- **Publication can endanger third parties.** A plan that names sources, witnesses or
  colleagues can harm them when released. Confidentiality is the default, and disclosure is never
  the automatic first step (rule `project.publication-safety`).
- **Friends keep their reasons.** An attestation stores only the SHA-256 digest of the friend's
  free-text basis.
- **Policies see counts, not content.** A policy's `ctx` holds no evidence payloads, keys or
  addresses.
- **Nothing in the engine phones home.** The evaluator has no I/O; the WASM build runs in the
  reader's browser.

## Never claimed

From ADR 0009 and rule `project.honest-status`: Grand Finale does not claim anonymity, censorship
resistance or security of any deployment. It makes no claim of an audit, a certification, a
supported provider, a production execution or compliance. It is not a legal will and transfers no
legal ownership.

## Reporting

What counts as a vulnerability and how to report one privately is in
[SECURITY.md](https://github.com/korczis/grand-finale/blob/main/SECURITY.md).

## References

<!-- gf:references:begin: written by cargo xtask gen from registry/references.toml -->

- <a id="ref-lamport-1982"></a>**Lamport et al., 1982.** L. Lamport, R. Shostak, M. Pease. *The Byzantine generals problem*. ACM Transactions on Programming Languages and Systems 4(3), 382-401, 1982. <https://doi.org/10.1145/357172.357176>
- <a id="ref-saltzer-1975"></a>**Saltzer and Schroeder, 1975.** J. H. Saltzer, M. D. Schroeder. *The protection of information in computer systems*. Proceedings of the IEEE 63(9), 1278-1308, 1975. <https://doi.org/10.1109/PROC.1975.9939>
- <a id="ref-shamir-1979"></a>**Shamir, 1979.** A. Shamir. *How to share a secret*. Communications of the ACM 22(11), 612-613, 1979. <https://doi.org/10.1145/359168.359176>

<!-- gf:references:end -->

## Related

[[Evidence and Trust]] · [[Actions and Recovery]] · [[Coordination and Distribution]] ·
[Threat model and privacy](https://ifever.dev/en/architecture/threat-model/)
