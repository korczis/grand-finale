// The words before a message must not hide it, and one person must not get it twice.
fn check(c) {
    common(c) + worded(c.prefix)
}
