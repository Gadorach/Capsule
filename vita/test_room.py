"""Exercise two Vita host clients against a disposable loopback Capsule server."""
import argparse
import re
import subprocess
import tempfile
from pathlib import Path


def run(server, client, games):
    with tempfile.TemporaryDirectory() as temp:
        pin = Path(temp) / "server.txt"
        with subprocess.Popen(
            [server], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True
        ) as service:
            players = []
            try:
                address = service.stdout.readline().strip()
                if not re.fullmatch(r"127\.0\.0\.1:\d+ [a-f0-9]{64}", address):
                    raise RuntimeError("Expected the loopback example's address and public key")
                pin.write_text(address, encoding="ascii")
                for role, (disc, cache) in zip(("room-host", "room-guest"), games):
                    players.append(subprocess.Popen(
                        [client, role, disc, cache, pin], stdout=subprocess.PIPE, text=True
                    ))
                reports = []
                for player in players:
                    output, _ = player.communicate(timeout=100)
                    print(output, end="")
                    if player.returncode or "Both players verified" not in output:
                        raise RuntimeError("Room check did not complete")
                    reports.append(re.findall(
                        r"^tick=(\d+) session=([0-9a-f]{16}) battle=([0-9a-f]{16})$",
                        output, re.MULTILINE
                    ))
                if reports[0] != reports[1] or [int(row[0]) for row in reports[0]] != list(range(120, 601, 120)):
                    raise RuntimeError("Missing or different checkpoints")
            finally:
                for player in players:
                    if player.poll() is None:
                        player.kill()
                        player.wait()
                try:
                    service.communicate("\n", timeout=10)
                except subprocess.TimeoutExpired:
                    service.kill()
                    service.wait()
                    raise


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path, help="compiled capsule_server loopback example")
    parser.add_argument("client", type=Path, help="compiled capsule_vita host preview")
    parser.add_argument("host", nargs=2, type=Path, metavar="PATH", help="host disc and cache")
    parser.add_argument("guest", nargs=2, type=Path, metavar="PATH", help="guest disc and cache")
    args = parser.parse_args()
    run(args.server.resolve(), args.client.resolve(), [args.host, args.guest])
