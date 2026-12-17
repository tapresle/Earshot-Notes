use super::*;

#[test]
fn uses_no_more_threads_than_cores() {
    let cores = std::thread::available_parallelism().unwrap().get();

    assert_eq!(threads() as usize, cores.min(DEFAULT_THREADS));
}

#[test]
fn holds_back_a_split_character_until_it_completes() {
    let mut stream = Utf8Stream::default();
    let euro = "€".as_bytes();

    assert_eq!(stream.push(b"a "), "a ");
    assert_eq!(stream.push(&euro[..2]), "");
    assert_eq!(stream.push(&euro[2..]), "€");
    assert_eq!(stream.finish(), "");
}

#[test]
fn replaces_invalid_bytes_instead_of_stalling() {
    let mut stream = Utf8Stream::default();

    assert_eq!(stream.push(&[b'a', 0xFF, b'b']), "a\u{FFFD}b");
}

#[test]
fn flushes_a_dangling_partial_character_at_the_end() {
    let mut stream = Utf8Stream::default();

    assert_eq!(stream.push(&"é".as_bytes()[..1]), "");
    assert_eq!(stream.finish(), "\u{FFFD}");
}
