// The mail provider's key proves the delivery and the account proves the sender: two secrets.
fn check(c) {
    common(c) + distinct(c, "signing_secret", "account")
}
