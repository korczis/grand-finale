// A source is matched letter by letter with the name each heartbeat carries, so a name that could
// never match is refused here, where the person can still see it.
fn check(c) {
    common(c) + source(c.source)
}
