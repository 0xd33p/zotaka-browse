use zotaka_js::ScriptSettings;
use zotaka_protocol::SnapshotOptions;

use crate::support::{paragraph_text, runtime_with};

#[test]
fn match_media_queries_listeners_and_viewport_are_consistent() {
    let html = r#"<html><head><title>Media</title><style>
      body { margin: 0; } p { margin: 0; }
    </style></head><body><p id="out-matches">pending</p><p id="out-viewport">pending</p>
    <p id="out-events">pending</p><script>
      let events = 0;
      function onChange() { events += 1; }
      const query = matchMedia("(min-width: 1000px)");
      query.addEventListener("change", onChange);
      query.addListener(onChange);
      query.removeEventListener("change", onChange);
      query.removeListener(onChange);
      document.getElementById("out-matches").textContent = "matches=" + [
        query.matches,
        matchMedia("(min-width: 2000px)").matches,
        matchMedia("(width: 1280px)").matches,
        matchMedia("(width: 1281px)").matches,
        matchMedia("(height: 800px)").matches,
        matchMedia("(min-height: 800px)").matches,
        matchMedia("(orientation: landscape)").matches,
        matchMedia("(orientation: portrait)").matches,
        matchMedia("not print").matches,
        matchMedia("screen and (min-width: 1200px)").matches,
      ].join(",");
      document.getElementById("out-viewport").textContent = "viewport=" + [
        window.innerWidth,
        window.innerHeight,
        document.documentElement.clientWidth,
        document.documentElement.clientHeight,
      ].join(",");
      document.getElementById("out-events").textContent = "events=" + events + "|media=" + query.media;
    </script></body></html>"#;
    let mut runtime = runtime_with(html, ScriptSettings::default());
    let snapshot = runtime
        .snapshot(&SnapshotOptions::default())
        .expect("snapshot");
    assert!(
        snapshot.page_errors.is_empty(),
        "{:?}",
        snapshot.page_errors
    );
    assert_eq!(
        paragraph_text(&snapshot.text, "matches="),
        "matches=true,false,true,false,true,true,true,false,true,true"
    );
    assert_eq!(
        paragraph_text(&snapshot.text, "viewport="),
        "viewport=1280,800,1280,800"
    );
    assert_eq!(
        paragraph_text(&snapshot.text, "events="),
        "events=0|media=(min-width: 1000px)"
    );
}
