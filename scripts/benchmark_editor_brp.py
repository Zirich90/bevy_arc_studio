"""Measure a running editor without changing the scene, camera or quality preset."""

import argparse
import json
import time
import urllib.request


def measure(port, warmup=12, seconds=8, intervals=3):
    if intervals < 1 or seconds <= 0 or warmup < 0:
        raise ValueError("Use positive intervals and seconds and a nonnegative warmup")
    data = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "brp_extras/get_diagnostics"}).encode()
    request = urllib.request.Request(
        f"http://127.0.0.1:{port}", data, {"Content-Type": "application/json"}
    )
    time.sleep(warmup)
    samples = []
    for i in range(intervals + 1):
        if i:
            time.sleep(seconds)
        with urllib.request.urlopen(request, timeout=15) as response:
            reply = json.load(response)
        if "error" in reply:
            raise RuntimeError(reply["error"])
        frame = int(reply["result"]["frame_count"])
        now = time.monotonic()
        if samples and frame <= samples[-1][1]:
            raise RuntimeError("Frame counter stopped or editor restarted")
        samples.append((now, frame))
    elapsed = samples[-1][0] - samples[0][0]
    frames = samples[-1][1] - samples[0][1]
    return dict(frames=frames, seconds=elapsed, fps=frames / elapsed, ms=1000 * elapsed / frames,
                intervals_fps=[(b - a) / (end - start)
                               for (start, a), (end, b) in zip(samples, samples[1:])])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, default=15702)
    parser.add_argument("--warmup", type=float, default=12)
    parser.add_argument("--seconds", type=float, default=8)
    parser.add_argument("--intervals", type=int, default=3)
    print(json.dumps(measure(**vars(parser.parse_args())), indent=2))
