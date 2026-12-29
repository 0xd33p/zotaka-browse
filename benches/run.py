import argparse
import json
import sys
from datetime import datetime, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import chrome_install
import config
import runner


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(prog="bench", description="Zotaka benchmark harness")
    parser.add_argument("--json", action="store_true", help="emit the result document as JSON to stdout")
    parser.add_argument("--download", action="store_true", help="download and verify the pinned chrome-headless-shell")
    parser.add_argument("--runs", type=int, default=config.DEFAULT_RUNS, help="runs per fixture/engine/series")
    parser.add_argument("--engines", default=",".join(config.ENGINE_NAMES), help="comma-separated engine names")
    parser.add_argument(
        "--fixtures",
        default=",".join(fixture["name"] for fixture in config.FIXTURES),
        help="comma-separated fixture names",
    )
    parser.add_argument("--out", type=Path, default=None, help="result JSON path")
    parser.add_argument("--no-write", action="store_true", help="do not write a result file")
    parser.add_argument(
        "--throughput-pages",
        type=int,
        default=config.DEFAULT_THROUGHPUT_PAGES,
        help="pages per throughput round",
    )
    parser.add_argument(
        "--throughput-concurrency",
        type=int,
        default=config.DEFAULT_THROUGHPUT_CONCURRENCY,
        help="concurrent workers per throughput round",
    )
    parser.add_argument(
        "--pss-interval-ms",
        type=float,
        default=config.DEFAULT_PSS_INTERVAL_MS,
        help="PSS sampling interval in ms (must be <= 10)",
    )
    return parser


def validate(args: argparse.Namespace) -> tuple[list[str], list[dict]]:
    if args.runs < 1:
        raise SystemExit("bench: --runs must be >= 1")
    if args.throughput_pages < 1:
        raise SystemExit("bench: --throughput-pages must be >= 1")
    if args.throughput_concurrency < 1:
        raise SystemExit("bench: --throughput-concurrency must be >= 1")
    if not (0 < args.pss_interval_ms <= config.MAX_PSS_INTERVAL_MS):
        raise SystemExit("bench: --pss-interval-ms must be in (0, 10]")
    engine_names = [name.strip() for name in args.engines.split(",") if name.strip()]
    if not engine_names:
        raise SystemExit("bench: at least one engine is required")
    for name in engine_names:
        if name not in config.ENGINE_NAMES:
            raise SystemExit(f"bench: unknown engine: {name}")
    fixture_names = [name.strip() for name in args.fixtures.split(",") if name.strip()]
    if not fixture_names:
        raise SystemExit("bench: at least one fixture is required")
    fixtures = [config.fixture_by_name(name) for name in fixture_names]
    return engine_names, fixtures


def human_report(payload: dict) -> str:
    lines = []
    for result in payload["results"]:
        status = result["status"]
        if status != "ok":
            lines.append(
                f"{result['engine']} {result['fixture']} {result['series']}: {status} - {result['reason']}"
            )
            continue
        metrics = result["metrics"]
        cold = metrics["cold_start_ms"]["median"]
        snapshot = metrics["snapshot_ms"]["median"]
        memory = metrics["peak_pss_bytes"]["median"]
        throughput = metrics["throughput_pages_per_second"]["median"]
        lines.append(
            f"{result['engine']} {result['fixture']} {result['series']}: "
            f"cold_start_ms={cold:.3f} snapshot_ms={snapshot:.3f} "
            f"peak_pss_bytes={memory} throughput_pages_per_second={throughput:.3f} "
            f"n={metrics['cold_start_ms']['n']}"
        )
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.download:
        report = chrome_install.download_and_report()
        if args.json:
            print(json.dumps(report, indent=2))
        else:
            print(f"chrome-headless-shell {report['version']} ready at {report['binary_path']}")
            print(f"archive sha256 {report['archive_sha256']}")
        return 0
    engine_names, fixtures = validate(args)
    payload = runner.run_suite(
        engine_names=engine_names,
        fixtures=fixtures,
        runs=args.runs,
        throughput_pages=args.throughput_pages,
        throughput_concurrency=args.throughput_concurrency,
        pss_interval_ms=args.pss_interval_ms,
    )
    output_path: Path | None = None
    if not args.no_write:
        if args.out is not None:
            output_path = args.out
        else:
            stamp = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H-%M-%SZ")
            output_path = config.RESULTS_DIR / f"run-{stamp}.json"
        payload["output_file"] = config.display_path(output_path)
        output_path.parent.mkdir(parents=True, exist_ok=True)
        output_path.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    if args.json:
        print(json.dumps(payload, indent=2))
    else:
        print(human_report(payload))
        if output_path is not None:
            print(f"result written to {config.display_path(output_path)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
