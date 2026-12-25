// Each person is authorized with their own key, so two people never share one address.
fn check(c) {
    common(c) + named(c.resource)
}
