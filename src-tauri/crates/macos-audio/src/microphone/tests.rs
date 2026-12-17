use super::*;

#[test]
fn lists_the_apps_using_the_microphone_without_this_one() {
    let users = mic_users().unwrap();
    assert!(users.iter().all(|u| u.pid != std::process::id() as i32));
}

struct FakeProcess {
    root: std::path::PathBuf,
    child: std::process::Child,
}

impl FakeProcess {
    fn start(relative: &str) -> Self {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "macos-audio-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let executable = root.join(relative);
        std::fs::create_dir_all(executable.parent().unwrap()).unwrap();
        std::fs::copy("/bin/sleep", &executable).unwrap();
        let child = std::process::Command::new(&executable)
            .arg("30")
            .spawn()
            .unwrap();
        Self { root, child }
    }

    fn pid(&self) -> i32 {
        self.child.id() as i32
    }
}

impl Drop for FakeProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn names_a_helper_after_the_app_it_is_bundled_in() {
    let helper = FakeProcess::start(
        "Fake.app/Contents/Frameworks/Fake Helper.app/Contents/MacOS/Fake Helper",
    );
    assert_eq!(process_app_name(helper.pid()), "Fake");
}

#[test]
fn names_a_process_outside_any_app_after_its_executable() {
    let tool = FakeProcess::start("bin/fake-tool");
    assert_eq!(process_app_name(tool.pid()), "fake-tool");
}

#[test]
fn names_a_process_that_is_gone_as_nothing() {
    assert_eq!(process_app_name(i32::MAX), "");
}
