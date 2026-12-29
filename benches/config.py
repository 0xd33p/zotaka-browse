from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
BENCH_DIR = REPO_ROOT / "benches"
FIXTURES_DIR = BENCH_DIR / "fixtures"
RESULTS_DIR = BENCH_DIR / "results"
DOWNLOADS_DIR = BENCH_DIR / "downloads"
BUDGETS_PATH = BENCH_DIR / "budgets.json"
SCHEMA_PATH = BENCH_DIR / "schema.json"

SCHEMA_VERSION = 1
HARNESS_NAME = "zotaka-bench"
DEFAULT_RUNS = 5
DEFAULT_THROUGHPUT_PAGES = 10
DEFAULT_THROUGHPUT_CONCURRENCY = 4
DEFAULT_PSS_INTERVAL_MS = 5.0
MAX_PSS_INTERVAL_MS = 10.0

CHROME_HEADLESS_SHELL_PIN = {
    "version": "159.0.8154.112",
    "platform": "linux64",
    "url": "https://storage.googleapis.com/chrome-for-testing-public/159.0.8154.112/linux64/chrome-headless-shell-linux64.zip",
    "sha256": "698e182d4e1144476a76e1453057a7cd8b4a5532270ff8813942df620b02a802",
    "archive_name": "chrome-headless-shell-linux64-159.0.8154.112.zip",
    "extract_dir_name": "chrome-headless-shell-linux64-159.0.8154.112",
    "binary_relative": "chrome-headless-shell-linux64/chrome-headless-shell",
}

FIXTURES = [
    {
        "name": "static",
        "path": "/static.html",
        "requires": [],
        "ready_expression": None,
    },
    {
        "name": "article",
        "path": "/article.html",
        "requires": [],
        "ready_expression": None,
    },
    {
        "name": "spa",
        "path": "/spa.html",
        "requires": ["js", "fetch"],
        "ready_expression": "document.documentElement.dataset.benchReady === '1'",
    },
    {
        "name": "form",
        "path": "/form.html",
        "requires": [],
        "ready_expression": None,
    },
    {
        "name": "dom5000",
        "path": "/dom5000.html",
        "requires": [],
        "ready_expression": None,
    },
]

SERIES = ["cold_cache", "warm_cache"]

ENGINE_NAMES = ["chrome-headless-shell", "zotaka"]

ENGINE_CAPABILITIES = {
    "chrome-headless-shell": {"js", "fetch", "css_layout", "forms"},
    "zotaka": {"css_layout"},
}

ENGINE_CAPABILITY_NOTES = {
    "chrome-headless-shell": {
        "js": True,
        "fetch": True,
        "css_layout": True,
        "forms": True,
        "snapshot": "cdp:Accessibility.getFullAXTree",
    },
    "zotaka": {
        "js": False,
        "js_runtime": True,
        "fetch": False,
        "css_layout": True,
        "forms": False,
        "snapshot": "protocol:snapshot",
    },
}

FIXTURE_BY_NAME = {fixture["name"]: fixture for fixture in FIXTURES}


def display_path(path) -> str:
    resolved = Path(path).resolve()
    try:
        return str(resolved.relative_to(REPO_ROOT))
    except ValueError:
        return str(resolved)


def fixture_by_name(name: str) -> dict:
    try:
        return FIXTURE_BY_NAME[name]
    except KeyError as error:
        raise ValueError(f"unknown fixture: {name}") from error


def missing_capabilities(engine_name: str, fixture: dict) -> list[str]:
    available = ENGINE_CAPABILITIES.get(engine_name, set())
    return [capability for capability in fixture["requires"] if capability not in available]
