"""Summarise the archived October 2026 scores. No model calls or dependencies."""
import json
from decimal import Decimal
from pathlib import Path

RESULTS = Path(__file__).resolve().parents[2] / "docs/agents/bakeoff-2026-10-16/results"


def load(task):
    rows = json.loads((RESULTS / f"{task}.json").read_text(encoding="utf-8"),
                      parse_float=Decimal)
    models = {r["model"]: r for r in rows}
    if len(models) != len(rows) or any(r["task"] != task for r in rows):
        raise ValueError(f"Duplicate model or wrong task in {task}")
    return models


def main():
    scout, implement, review = map(load, ("t1", "t2", "t3"))
    if not scout.keys() == implement.keys() == review.keys():
        raise ValueError("Model sets differ between tasks")
    passed = []
    for model in sorted(scout):
        a, b, c = (task[model] for task in (scout, implement, review))
        x, y, z = (row["score"] for row in (a, b, c))
        if (a["rc"] == b["rc"] == c["rc"] == 0
                and x["pass"] and x["unchanged"]
                and y["pass"] and y["hidden"] == "21/21"
                and z["found"] == 5 and z["fp"] == 0 and z["unchanged"]):
            passed.append(b)
    prices = [r["cost"] for r in passed if r.get("cost") and r["cost"] > 0]
    print(f"Passed all three: {len(passed)}/{len(scout)}")
    print(f"Positive implementation prices: {len(prices)}/{len(passed)}")
    if prices:
        low, high = min(prices), max(prices)
        print(f"Notional price spread: {high} / {low} = {high / low:.1f}x")


if __name__ == "__main__":
    main()
