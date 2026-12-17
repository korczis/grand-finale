// policy.escalate v1: escalate to friends as soon as one window elapses with verified silence.
// Functions only; the host calls them with a ctx map and enforces every answer's bounds.

fn route(ctx) {
    "escalate"
}

// Grace period for friends, in hours (host bounds: the node's min_grace..max_grace).
fn grace_hours(ctx) {
    72
}

// Friends' quorum threshold (the host only lets a policy raise it).
fn threshold(ctx) {
    ctx.threshold
}
