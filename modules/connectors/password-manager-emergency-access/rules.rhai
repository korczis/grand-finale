// Each emergency contact is a person of their own, so two people never share one address.
fn check(c) {
    common(c) + named(c.resource)
}
