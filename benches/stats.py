import math


def quantile(sorted_values: list[float], fraction: float) -> float:
    if not sorted_values:
        raise ValueError("quantile requires at least one value")
    if fraction < 0.0 or fraction > 1.0:
        raise ValueError("quantile fraction must be between 0 and 1")
    if len(sorted_values) == 1:
        return float(sorted_values[0])
    position = (len(sorted_values) - 1) * fraction
    lower_index = math.floor(position)
    upper_index = math.ceil(position)
    lower = float(sorted_values[lower_index])
    upper = float(sorted_values[upper_index])
    weight = position - lower_index
    return lower + (upper - lower) * weight


def summarize(samples: list[float], digits: int | None = None) -> dict | None:
    if not samples:
        return None
    ordered = sorted(float(sample) for sample in samples)
    summary = {
        "n": len(ordered),
        "min": ordered[0],
        "median": quantile(ordered, 0.5),
        "p95": quantile(ordered, 0.95),
        "max": ordered[-1],
        "mean": sum(ordered) / len(ordered),
    }
    if digits is not None:
        for key in ("min", "median", "p95", "max", "mean"):
            summary[key] = round(summary[key], digits)
    return summary


def split_work(total: int, workers: int) -> list[int]:
    base = total // workers
    remainder = total % workers
    return [base + (1 if index < remainder else 0) for index in range(workers)]
