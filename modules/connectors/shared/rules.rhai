// What the connectors' rules share. The host puts this before each connector's own rules.rhai, so a
// rule calls these by name; the sandbox allows no import. A rule may only refuse: an empty list
// lets the binding go on to the checks that follow, and nothing here can allow what they refuse.
//
// `c` holds every setting by its name ("" when it is not given), and the lists `channels`,
// `recipients` and `addresses` (the references of the recipients, in the same order).

fn refuse(code, field) {
    #{ code: code, field: field }
}

// Whether a list holds one value twice.
fn repeats(list) {
    for (value, i) in list {
        if list.index_of(value) != i {
            return true;
        }
    }
    false
}

// What holds for every connector: no channel twice, no two recipients at one address.
fn common(c) {
    let found = [];
    if repeats(c.channels) {
        found.push(refuse("channel_twice", "channels"));
    }
    if repeats(c.addresses) {
        found.push(refuse("shared_address", "recipients"));
    }
    found
}

// Two settings must not name the same secret: a key pasted into the field of an account would
// make every genuine reply refused, and nobody would see why.
fn distinct(c, a, b) {
    if c[a] != "" && c[a] == c[b] {
        [refuse("same_reference", b)]
    } else {
        []
    }
}

fn worded(prefix) {
    let words = prefix;
    words.trim();
    if prefix != "" && words == "" {
        return [refuse("prefix_blank", "prefix")];
    }
    if prefix.len() > 40 {
        return [refuse("prefix_long", "prefix")];
    }
    []
}

fn attesters(names) {
    let list = [];
    for name in names.split(",") {
        name.trim();
        list.push(name);
    }
    if repeats(list) { [refuse("attester_twice", "attesters")] } else { [] }
}

// The name of a source of events: a space or a capital in it would silently never match.
fn source(name) {
    for letter in name {
        if !"abcdefghijklmnopqrstuvwxyz0123456789.-".contains(letter) {
            return [refuse("source_name", "source")];
        }
    }
    []
}

// The id a plan names a resource by, never empty. One a plan can never hold would match no effect, and the
// binding would silently do nothing.
fn named(resource) {
    let found = resource == "" || resource.len() > 64;
    for (letter, i) in resource {
        let allowed = if i == 0 {
            "abcdefghijklmnopqrstuvwxyz"
        } else {
            "abcdefghijklmnopqrstuvwxyz0123456789._-"
        };
        if !allowed.contains(letter) {
            found = true;
        }
    }
    if found { [refuse("resource_name", "resource")] } else { [] }
}

// An ownership has one next owner.
fn one_successor(c) {
    if c.recipients.len() > 1 { [refuse("one_successor", "recipients")] } else { [] }
}
