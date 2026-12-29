import time
from datetime import datetime, timezone
from pathlib import Path

import config
import machine
import page_cache
from engines.chrome import ChromeEngine
from engines.zotaka import ZotakaEngine
from fixture_server import FixtureServer
from stats import summarize


def build_engine(name: str):
    if name == "chrome-headless-shell":
        return ChromeEngine()
    if name == "zotaka":
        return ZotakaEngine()
    raise ValueError(f"unknown engine: {name}")


def _bytes_summary(samples: list[float]) -> dict | None:
    summary = summarize(samples)
    if summary is None:
        return None
    for key in ("min", "median", "p95", "max", "mean"):
        summary[key] = int(round(summary[key]))
    return summary


def _unsupported_result(engine_name: str, fixture: dict, series: str, missing: list[str]) -> dict:
    reason = (
        f"fixture requires {', '.join(missing)}; "
        f"{engine_name} does not support {', '.join(missing)} yet"
    )
    return {
        "engine": engine_name,
        "fixture": fixture["name"],
        "series": series,
        "status": "unsupported",
        "reason": reason,
        "missing_capabilities": missing,
        "samples": [],
        "throughput_rounds": [],
        "metrics": {
            "cold_start_ms": None,
            "snapshot_ms": None,
            "peak_pss_bytes": None,
            "throughput_pages_per_second": None,
        },
        "conditions": {
            "runs": 0,
            "pss_method": None,
            "throughput": None,
        },
    }


def _cache_prepare(series: str, files: list[Path], cold_method: str) -> dict:
    if series == "cold_cache":
        return page_cache.evict_files(files, cold_method)
    return page_cache.preload_files(files)


def run_series(
    engine,
    fixture: dict,
    series: str,
    url: str,
    cache_files: list[Path],
    cold_method: str,
    runs: int,
    throughput_pages: int,
    throughput_concurrency: int,
    pss_interval_ms: float,
) -> dict:
    samples = []
    for run_index in range(1, runs + 1):
        _cache_prepare(series, cache_files, cold_method)
        sample = engine.measure_run(url, fixture["ready_expression"], pss_interval_ms)
        sample["run"] = run_index
        sample["series"] = series
        samples.append(sample)
    throughput_rounds = []
    for round_index in range(1, runs + 1):
        _cache_prepare(series, cache_files, cold_method)
        round_result = engine.measure_throughput_round(
            url,
            fixture["ready_expression"],
            throughput_concurrency,
            throughput_pages,
        )
        round_result["round"] = round_index
        round_result["series"] = series
        throughput_rounds.append(round_result)
    metrics = {
        "cold_start_ms": summarize([item["cold_start_ms"] for item in samples], digits=3),
        "snapshot_ms": summarize([item["snapshot_ms"] for item in samples], digits=3),
        "peak_pss_bytes": _bytes_summary([item["peak_pss_bytes"] for item in samples]),
        "throughput_pages_per_second": summarize(
            [item["pages_per_second"] for item in throughput_rounds], digits=3
        ),
    }
    conditions = {
        "runs": runs,
        "cache_series": series,
        "cache_method": cold_method if series == "cold_cache" else page_cache.PRELOAD_METHOD,
        "cache_target_files": len(cache_files),
        "pss_method": samples[0]["pss_method"] if samples else None,
        "pss_sampling_interval_ms": pss_interval_ms,
        "pss_observed_max_gap_ms": round(
            max(item["pss_observed_max_gap_ms"] for item in samples), 3
        )
        if samples
        else None,
        "pss_min_samples_per_run": min(item["pss_samples"] for item in samples)
        if samples
        else 0,
        "throughput": {
            "concurrency": throughput_concurrency,
            "pages_per_round": throughput_pages,
            "rounds": runs,
            "engine_start_excluded": True,
        },
    }
    return {
        "engine": engine.name,
        "fixture": fixture["name"],
        "series": series,
        "status": "ok",
        "reason": None,
        "missing_capabilities": [],
        "samples": samples,
        "throughput_rounds": throughput_rounds,
        "metrics": metrics,
        "conditions": conditions,
    }


def _unavailable_result(engine_name: str, fixture: dict, series: str, reason: str) -> dict:
    result = _unsupported_result(engine_name, fixture, series, [])
    result["status"] = "unavailable"
    result["reason"] = reason
    return result


def run_suite(
    engine_names: list[str],
    fixtures: list[dict],
    runs: int,
    throughput_pages: int,
    throughput_concurrency: int,
    pss_interval_ms: float,
) -> dict:
    engines = []
    unavailable: list[tuple[str, str]] = []
    engine_metadata = []
    for name in engine_names:
        try:
            engine = build_engine(name)
        except RuntimeError as error:
            unavailable.append((name, str(error)))
            engine_metadata.append(
                {
                    "name": name,
                    "available": False,
                    "reason": str(error),
                    "capabilities": config.ENGINE_CAPABILITY_NOTES.get(name, {}),
                }
            )
            continue
        cache_files = engine.cache_targets()
        engines.append((engine, cache_files))
        metadata = engine.metadata()
        metadata["available"] = True
        engine_metadata.append(metadata)
    cold_method = page_cache.detect_cold_cache_method()
    cache_methods = {
        "cold": cold_method,
        "cold_detection": "writable /proc/sys/vm/drop_caches checked; otherwise posix_fadvise(DONTNEED)",
        "warm": page_cache.PRELOAD_METHOD,
        "cold_available": cold_method == page_cache.DROP_CACHES_METHOD,
        "scope": "engine install files, ldd dependencies, fixture files",
    }
    machine_spec = machine.collect_machine_spec(engine_metadata, cache_methods)
    results = []
    with FixtureServer() as server:
        for name, reason in unavailable:
            for fixture in fixtures:
                for series in config.SERIES:
                    results.append(_unavailable_result(name, fixture, series, reason))
        for engine, cache_files in engines:
            for fixture in fixtures:
                url = server.url(fixture["path"])
                missing = config.missing_capabilities(engine.name, fixture)
                if missing:
                    for series in config.SERIES:
                        results.append(_unsupported_result(engine.name, fixture, series, missing))
                    continue
                for series in config.SERIES:
                    results.append(
                        run_series(
                            engine=engine,
                            fixture=fixture,
                            series=series,
                            url=url,
                            cache_files=cache_files,
                            cold_method=cold_method,
                            runs=runs,
                            throughput_pages=throughput_pages,
                            throughput_concurrency=throughput_concurrency,
                            pss_interval_ms=pss_interval_ms,
                        )
                    )
    generated_at = datetime.now(timezone.utc).isoformat().replace("+00:00", "Z")
    return {
        "schema_version": config.SCHEMA_VERSION,
        "harness": config.HARNESS_NAME,
        "generated_at": generated_at,
        "machine": machine_spec,
        "config": {
            "runs": runs,
            "fixtures": [fixture["name"] for fixture in fixtures],
            "engines": engine_names,
            "series": config.SERIES,
            "throughput_pages_per_round": throughput_pages,
            "throughput_concurrency": throughput_concurrency,
            "throughput_engine_start_excluded": True,
            "pss_method": "smaps_rollup",
            "pss_sampling_interval_ms": pss_interval_ms,
            "pss_interval_contract_max_ms": config.MAX_PSS_INTERVAL_MS,
            "page_cache": cache_methods,
            "fixture_server": "loopback http://127.0.0.1:<ephemeral>",
            "network_conditions": "loopback",
        },
        "fixtures": fixtures,
        "engines": engine_metadata,
        "results": results,
    }
