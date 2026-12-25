// The gateway's key proves the delivery and the number proves the sender: two secrets.
fn check(c) {
    common(c) + distinct(c, "signing_secret", "account")
}
