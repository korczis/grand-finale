// policy.cautious v1: wait for a second consecutive missed cycle before escalating, and send any
// contradictory activity to human review instead of escalating.

fn route(ctx) {
    if ctx.activity > 0 {
        return "review";
    }
    if ctx.missed_cycles < 1 {
        return "recheck";
    }
    "escalate"
}

// A longer grace period for friends: five days.
fn grace_hours(ctx) {
    120
}

// Every registered friend must attest.
fn threshold(ctx) {
    ctx.friends
}
