// Each person gets a token of their own, so two people never share one address.
fn check(c) {
    common(c) + named(c.resource)
}
