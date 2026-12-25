// Several people may get access, each through their own account.
fn check(c) {
    common(c) + named(c.resource)
}
