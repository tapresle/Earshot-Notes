use super::*;
use std::cell::RefCell;

struct Recorded {
    response: Result<(u16, &'static str), &'static str>,
    asked: RefCell<Vec<String>>,
}

impl Recorded {
    fn ok(status: u16, body: &'static str) -> Self {
        Self {
            response: Ok((status, body)),
            asked: RefCell::default(),
        }
    }
}

impl Fetch for Recorded {
    fn get(&self, url: &str) -> Result<Response, String> {
        self.asked.borrow_mut().push(url.to_owned());
        self.response
            .map(|(status, body)| Response {
                status,
                body: body.to_owned(),
            })
            .map_err(str::to_owned)
    }
}

const RELEASE_0_2_0: &str = r#"{
        "tag_name": "v0.2.0",
        "name": "Earshot Notes 0.2.0",
        "draft": false,
        "prerelease": false,
        "html_url": "https://example.com/not-used",
        "published_at": "2026-11-02T18:00:00Z",
        "body": "Released November 2, 2026.\n\n## Improved\n\n- **Faster summaries.** ([#90](https://github.com/tapresle/Earshot-Notes/issues/90))\n\n## Download\n\n`Earshot-Notes_0.2.0_aarch64.dmg`, SHA-256: `abc123`\n"
    }"#;

#[test]
fn finds_a_newer_release_and_its_notes() {
    let github = Recorded::ok(200, RELEASE_0_2_0);

    let found = check(&github, "0.1.6").unwrap();

    assert_eq!(*github.asked.borrow(), vec![LATEST_RELEASE.to_owned()]);
    assert_eq!(
        found,
        UpdateCheck {
            current: "0.1.6".into(),
            latest: "0.2.0".into(),
            newer: true,
            notes: "Released November 2, 2026.\n\n### Improved\n\n- **Faster summaries.** (#90)"
                .into(),
        }
    );
}

#[test]
fn reports_no_update_for_the_same_or_an_older_release() {
    let github = Recorded::ok(200, RELEASE_0_2_0);

    assert!(!check(&github, "0.2.0").unwrap().newer);
    assert!(!check(&github, "0.10.0").unwrap().newer);
}

#[test]
fn explains_each_failure() {
    let offline = Recorded {
        response: Err("dns lookup failed"),
        asked: RefCell::default(),
    };
    assert_eq!(
        check(&offline, "0.1.6"),
        Err(UpdateError::Network("dns lookup failed".into()))
    );
    assert_eq!(
        check(&Recorded::ok(404, r#"{"message":"Not Found"}"#), "0.1.6"),
        Err(UpdateError::NoRelease)
    );
    assert_eq!(
        check(
            &Recorded::ok(403, r#"{"message":"API rate limit exceeded"}"#),
            "0.1.6"
        ),
        Err(UpdateError::RateLimited)
    );
    assert_eq!(
        check(&Recorded::ok(502, ""), "0.1.6"),
        Err(UpdateError::Status(502))
    );
    assert!(matches!(
        check(&Recorded::ok(200, "<html>"), "0.1.6"),
        Err(UpdateError::Unreadable(_))
    ));
    assert!(matches!(
        check(&Recorded::ok(200, r#"{"tag_name":"nightly"}"#), "0.1.6"),
        Err(UpdateError::Unreadable(_))
    ));
}

#[test]
fn reads_only_plain_versions() {
    assert_eq!("0.1.6".parse::<Version>(), Ok(Version(0, 1, 6)));
    assert_eq!("v12.0.3".parse::<Version>(), Ok(Version(12, 0, 3)));
    for bad in [
        "",
        "1.2",
        "1.2.3.4",
        "1.2.x",
        "1..3",
        "v1.2.3-beta",
        "1.2.3/../x",
        " 1.2.3",
    ] {
        assert!(bad.parse::<Version>().is_err(), "{bad:?} should be refused");
    }
    assert!(Version(0, 10, 0) > Version(0, 9, 9));
}

#[test]
fn builds_the_release_page_from_the_version_only() {
    assert_eq!(
        release_page("0.2.0").unwrap(),
        "https://github.com/tapresle/Earshot-Notes/releases/tag/v0.2.0"
    );
    assert!(release_page("0.2.0/../../evil").is_err());
}

#[test]
fn turns_links_into_their_text() {
    assert_eq!(
        without_links("See [#41](https://x/41) and [the notes](https://x/n)."),
        "See #41 and the notes."
    );
    assert_eq!(
        without_links("[not a link] and [half](open"),
        "[not a link] and [half](open"
    );
}

#[test]
#[ignore = "needs the network"]
fn reads_a_real_github_release() {
    let response = HttpFetch::default()
        .get("https://api.github.com/repos/tauri-apps/tauri/releases/latest")
        .unwrap();

    assert_eq!(response.status, 200);
    let release: Release = serde_json::from_str(&response.body).unwrap();
    assert!(!release.tag_name.is_empty());
}

#[test]
fn leaves_out_only_the_download_section_and_lowers_headings() {
    let notes = "Intro\n\n## Download\n\nfile, SHA-256: `x`\n\n## License\n\nGPL";

    assert_eq!(display_notes(notes), "Intro\n\n### License\n\nGPL");
}
