// A registrar moves a domain to one holder, and a transfer that started cannot be asked for again.
fn check(c) {
    common(c) + named(c.resource) + one_successor(c)
}
