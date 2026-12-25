// One person counts once, so a verifier named twice is a mistake to see before it matters.
fn check(c) {
    common(c) + attesters(c.attesters)
}
