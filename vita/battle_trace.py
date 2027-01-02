"""Export a Capsule Debug .vptrace, including fights larger than the GUI limit.

Put VitaDebugger/profiler/tools on PYTHONPATH. Only the name dictionary and
header go through the upstream whole-file decoder. Read v1 events in order;
different worker threads can publish interleaved records and timestamps.
"""

import argparse
import csv
import struct
import sys
from collections import Counter
from contextlib import ExitStack
from pathlib import Path

import vitaprofiler_trace as vp


ZONES = ("Frame wait", "Asset loading", "Draw", "Present")
PHASES = ("Prepare us per tick", "AI us per tick", "Move us per tick", "Resolve us per tick")
RECORDS = {
    "Capsule capture": "<3Q",
    "Fighter update": "<5Q24s24s24s24s",
    "Projectile phase": "<3Q2I512s",
    "Projectile contact": "<4Q6f8s8s24sQ6f",
    "Long frame": "<16Q",
    "Slow frame": "<9Q",
    "Capture end": "<2Q",
}


def text(value):
    return value.partition(b"\0")[0].decode("utf-8", errors="replace")


def details(name, values, write):
    if name == "Fighter update":
        write("moves", "start_us tick elapsed_us unit action_tick borg body action role",
              (*values[:5], *map(text, values[5:])))
    elif name == "Projectile contact":
        start, tick, elapsed, flags, *rest = values
        write("contacts", "start_us tick response_us guarded shield beam hp_before hp_after "
              "recoil x y z fighter target shot held_ray pierces number from_x from_y from_z to_x to_y to_z",
              (start, tick, elapsed, flags & 1, flags >> 1 & 1, flags >> 2 & 1,
               *rest[:6], *map(text, rest[6:9]), flags >> 3 & 1, flags >> 4 & 1, *rest[9:]))
    elif name == "Projectile phase":
        groups = []
        for owner, count, *labels in struct.iter_unpack("<II8s24s24s", values[-1]):
            if count:
                groups.append((owner, count, *map(text, labels)))
        for group in groups or [("", 0, "", "", "")]:
            write("volleys", "start_us tick phase_us total other owner count fighter shot behaviour",
                  (*values[:5], *group))
    elif name == "Long frame":
        write("long", "start_us tick ticks units shots wait_us assets_us draw_us present_us "
              "fx_us prep_us ai_us move_us resolve_us projectile_us strikes_us", values)
    elif name == "Slow frame":
        write("slow", "end_us tick shots loads wait_us assets_us draw_us fx_us present_us", values)


def export(path):
    with ExitStack() as files:
        stream = files.enter_context(path.open("rb"))
        prefix = stream.read(vp.NAME_HEADER.size)
        if len(prefix) != vp.NAME_HEADER.size:
            raise ValueError("Missing profiler dictionary")
        size = vp.NAME_HEADER.unpack(prefix)[6]
        if not len(prefix) <= size <= 4096:
            raise ValueError("Unexpected Capsule profiler dictionary size")
        trace = vp.decode_capture(prefix + stream.read(size - len(prefix) + vp.WIRE_HEADER.size))
        labels = [item.name for item in trace.names.values() if not item.flags]
        full = "Capsule capture" in labels
        fields = ["frame", "start_us", "frame_us", "simulation_us_per_tick"]
        counters = set(labels) - {"Frame"} - RECORDS.keys()
        required = counters - {"Draw preemptions"} if full else {*ZONES, *PHASES, "Ticks"}
        fields += sorted(counters)
        writers = {}

        def write(suffix, columns, values):
            if suffix not in writers:
                dest = path.with_name(f"{path.stem}-{suffix}.csv")
                out = files.enter_context(dest.open("w", newline="", encoding="utf-8"))
                writers[suffix] = csv.writer(out)
                writers[suffix].writerow(columns.split() if isinstance(columns, str) else columns)
            writers[suffix].writerow(values)

        pending = {}
        counts = Counter()
        clocks = Counter()
        row = footer = None
        elapsed = ticks = peak = skipped = segments = 0
        incomplete = False
        while raw := stream.read(vp.WIRE_EVENT.size):
            if len(raw) != vp.WIRE_EVENT.size or footer is not None:
                incomplete = True
                break
            ts, value, key, thread, serial, kind, flags = vp.WIRE_EVENT.unpack(raw)
            name = trace.resolve_name(key)
            if kind >= vp.EVENT_CUSTOM:
                # One partial record per producer. A missing word invalidates
                # only that record, even if the queue recovers mid-sample.
                index = kind - vp.EVENT_CUSTOM
                if name not in RECORDS or not flags & vp.EVENT_FLAG_RAW_VALUE:
                    incomplete = True
                    continue
                if index == 0:
                    incomplete |= thread in pending
                    pending[thread] = (serial, name, bytearray())
                record = pending.get(thread)
                if not record or record[:2] != (serial, name) or len(record[2]) != index * 8:
                    incomplete = True
                    pending.pop(thread, None)
                    continue
                data = record[2]
                data.extend(struct.pack("<q", value))
                if len(data) == struct.calcsize(RECORDS[name]):
                    del pending[thread]
                    values = struct.unpack(RECORDS[name], data)
                    counts[name] += 1
                    if name == "Capsule capture":
                        start, source, seed = values
                        incomplete |= start != trace.header.stream_start_us or source > 2
                        print(f"source={source} seed={seed} start_us={start}")
                    elif name == "Capture end":
                        footer = values
                    else:
                        details(name, values, write)
            elif kind == vp.EVENT_FRAME:
                if flags & vp.EVENT_FLAG_FIRST:
                    segments += 1
                elif (value > 0 and row and required.issubset(row)
                      and row["start_us"] + value == ts and row["frame"] + 1 == serial):
                    if full and row["frame"] != counts["frames"]:
                        incomplete = True
                    row["frame_us"] = value
                    row["simulation_us_per_tick"] = sum(row[k] for k in PHASES)
                    write("frames", fields, [row.get(k, "") for k in fields])
                    counts["frames"] += 1
                    if "CPU MHz" in row:
                        clocks[row["CPU MHz"]] += 1
                    elapsed += value
                    peak = max(peak, value)
                    ticks += row["Ticks"]
                    skipped += max(0, row["Ticks"] - 1)
                elif full:
                    incomplete = True
                row = {"frame": serial, "start_us": ts}
            elif row and kind in (vp.EVENT_COUNTER, vp.EVENT_ZONE_END):
                row[name] = value

        print(f"{path.name}: {counts['frames']} frames, {segments} segments, {elapsed/1e6:.3f} s")
        if elapsed:
            print(f"{counts['frames']*1e6/elapsed:.2f} FPS, {ticks*1e6/elapsed:.2f} ticks/s, "
                  f"{skipped} skipped snapshots, worst frame {peak/1000:.2f} ms")
        if clocks:
            print("Frames by CPU clock: " + ", ".join(
                f"{mhz} MHz: {count}" for mhz, count in sorted(clocks.items())))
        for name in RECORDS:
            if counts[name] and name not in ("Capsule capture", "Capture end"):
                print(f"{name}: {counts[name]}")
        if footer:
            print(f"Footer: {footer[0]} frames, {footer[1]} dropped events")
        if full and (counts["Capsule capture"] != 1 or footer != (counts["frames"], 0)):
            incomplete = True
        if incomplete or pending:
            print("Incomplete trace: exported complete intervals and records only.")
            return False
        if not full:
            print("Legacy trace: no end marker to verify.")
        return True


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path)
    try:
        sys.exit(0 if export(parser.parse_args().trace) else 1)
    except (OSError, ValueError, vp.TraceFormatError) as exc:
        parser.error(str(exc))
