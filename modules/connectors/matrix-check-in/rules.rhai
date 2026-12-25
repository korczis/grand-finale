// The homeserver's token, the plan's room and the person's account are three different things.
fn check(c) {
    common(c)
        + distinct(c, "hs_token", "room")
        + distinct(c, "hs_token", "account")
        + distinct(c, "room", "account")
}
