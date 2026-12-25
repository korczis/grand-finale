// The webhook's token proves Telegram and the account proves the person: two secrets.
fn check(c) {
    common(c) + distinct(c, "secret_token", "account")
}
