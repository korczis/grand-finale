// Setting a repository public twice changes nothing, so a repeat is safe; the mistake to catch is a
// binding for a resource no plan can name.
fn check(c) {
    common(c) + named(c.resource)
}
