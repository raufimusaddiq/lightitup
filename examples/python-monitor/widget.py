import json
import sys


def main() -> None:
    sources: dict = {}
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        msg = json.loads(line)
        if msg.get("type") == "source":
            sources[msg["topic"]] = msg.get("data", {})

    cpu = sources.get("system.cpu", {})
    gpu = sources.get("system.gpu", {})
    cpu_pct = float(cpu.get("usage") or 0)
    gpu_name = str(gpu.get("name") or "GPU")[:24]
    vram_used = float(gpu.get("vramUsedMb") or 0)
    vram_budget = float(gpu.get("vramBudgetMb") or 0)

    tree = {
        "kind": "Box",
        "style": {
            "width": 280,
            "height": 104,
            "display": "flex",
            "flexDirection": "column",
            "justifyContent": "space-between",
            "padding": 16,
            "borderRadius": 14,
            "background": "rgba(20, 20, 19, 0.72)",
            "borderWidth": 1,
            "borderColor": "rgba(255, 255, 255, 0.14)",
        },
        "children": [
            {
                "kind": "Text",
                "text": gpu_name,
                "style": {"fontSize": 13, "fontWeight": "semibold", "color": "#f6f5f1", "maxLines": 1},
            },
            {
                "kind": "Text",
                "text": f"CPU {cpu_pct:.0f}%   VRAM {vram_used:.0f} / {vram_budget:.0f} MB",
                "style": {"fontSize": 12, "color": "rgba(246, 245, 241, 0.72)", "fontVariant": "tabular-nums"},
            },
            {
                "kind": "Text",
                "text": "Tier 2 Polyglot Python NDJSON",
                "style": {"fontSize": 11, "color": "#ff5a36"},
            },
        ],
    }
    print(json.dumps({"type": "render", "tree": tree}), flush=True)


if __name__ == "__main__":
    main()
