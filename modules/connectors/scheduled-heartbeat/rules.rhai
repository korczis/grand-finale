// A source is matched letter by letter with the name each heartbeat carries. A name with a space or
// a capital would silently never match, so it is refused here, where the person can still see it.
fn check(c) {
    let found = common(c);
    for letter in c.source {
        if !"abcdefghijklmnopqrstuvwxyz0123456789.-".contains(letter) {
            found.push(refuse("source_name", "source"));
            break;
        }
    }
    found
}
