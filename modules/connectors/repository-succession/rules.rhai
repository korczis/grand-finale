// A transfer cannot be taken back by the plan, so it must be clear who the one next owner is.
fn check(c) {
    common(c) + named(c.resource) + one_successor(c)
}
