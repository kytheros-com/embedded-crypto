#!/usr/bin/env python3
"""Operator-gated FLT-04-001..002 deployment and SWD evidence runner.

PASS here is provisional pending independent engineering review.
Every external command retains its complete stdout and stderr.
"""

import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

from build import BOARD, CONFIGS

BASELINE = BOARD / "stm32u5a5zj-original-option-bytes.txt"
HOTPLUG = ["-c", "port=SWD", "mode=HOTPLUG", "freq=1000"]
UNDER_RESET = ["-c", "port=SWD", "mode=UR", "freq=1000"]
CPUID = 0x410F_D214
SENTINEL = 0xA5C3_5A3C
WORKING_VALUE = 0xA607_4B19
LOAD_SENTINEL = 0xA55A_5AA5
OPTION_NAMES = (
    "RDP", "BOR_LEV", "TZEN", "nRST_STOP", "nRST_STDBY",
    "nRST_SHDW", "SRAM_RST", "IWDG_SW", "IWDG_STOP",
    "IWDG_STDBY", "WWDG_SW", "SWAP_BANK", "BKPRAM_ECC",
    "SRAM3_ECC", "SRAM2_ECC", "SRAM2_RST", "nSWBOOT0",
    "nBOOT0", "PA15_PUPEN", "IO_VDD_HSLV", "IO_VDDIO2_HSLV",
    "NSBOOTADD0", "NSBOOTADD1", "WRP1A_PSTRT", "WRP1A_PEND",
    "UNLOCK_1A", "WRP1B_PSTRT", "WRP1B_PEND", "UNLOCK_1B",
    "WRP2A_PSTRT", "WRP2A_PEND", "UNLOCK_2A", "WRP2B_PSTRT",
    "WRP2B_PEND", "UNLOCK_2B",
)


def utc():
    return datetime.now(timezone.utc).isoformat(timespec="seconds")


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def command(programmer, arguments, folder, name):
    path = folder / f"{name}.txt"
    if path.exists():
        raise RuntimeError(f"Refusing to overwrite evidence: {path}")
    full = [programmer, *map(str, arguments)]
    started = utc()
    result = subprocess.run(full, text=True, capture_output=True,
                            check=False)
    ended = utc()
    path.write_text(
        f"start_utc={started}\ncommand={json.dumps(full)}\n"
        f"exit={result.returncode}\nend_utc={ended}\n"
        f"--- stdout ---\n{result.stdout}\n"
        f"--- stderr ---\n{result.stderr}\n",
        encoding="utf-8",
    )
    if result.returncode:
        raise RuntimeError(f"Programmer command failed; see {path}")
    return result.stdout + result.stderr


def option_fields(text):
    text = re.sub(r"\x1b\[[0-9;]*m", "", text)
    return {
        key: int(value, 16)
        for key, value in re.findall(
            r"^\s*([A-Za-z][A-Za-z0-9_]+)\s*:\s*0x([0-9A-Fa-f]+)",
            text, re.MULTILINE,
        )
    }


def parse_words(output, address, count):
    words = {}
    plain = re.sub(r"\x1b\[[0-9;]*m", "", output)
    for line in plain.splitlines():
        match = re.match(
            r"^\s*(?:0x)?([0-9A-Fa-f]{8})\s*:\s*"
            r"((?:(?:0x)?[0-9A-Fa-f]{8}\s*)+)$", line,
        )
        if match:
            start = int(match[1], 16)
            values = [int(x, 16) for x in
                      re.findall(r"(?:0x)?([0-9A-Fa-f]{8})", match[2])]
            for index, value in enumerate(values):
                location = start + 4 * index
                if location in words:
                    raise RuntimeError("Duplicate SWD word address")
                words[location] = value
        elif re.match(r"^\s*(?:0x)?[0-9A-Fa-f]+\s*:", line):
            raise RuntimeError(f"Malformed SWD word line: {line}")
    expected = {address + 4 * index for index in range(count)}
    if set(words) != expected:
        raise RuntimeError(
            f"Incomplete SWD read at {address:#010x}: "
            f"expected {count}, observed {len(words)} words"
        )
    return [words[address + 4 * index] for index in range(count)]


def read_words(programmer, folder, name, address, count):
    output = command(
        programmer, [*HOTPLUG, "-r32", f"0x{address:08X}",
                     f"0x{count * 4:X}"], folder, name,
    )
    return parse_words(output, address, count)


def baseline_check(programmer, folder, connection):
    folder.mkdir(parents=True, exist_ok=False)
    info = command(programmer, connection, folder, "board-info")
    if not re.search(r"Device\s*ID[^\n]*0x0*481\b", info, re.I):
        raise RuntimeError("Device ID 0x481 not established")
    if not re.search(r"\b(?:Revision|Rev)\b[^\n]*\bX\b", info, re.I):
        raise RuntimeError("Silicon revision X not established")
    if "003800353335511835383531" not in info:
        raise RuntimeError("Expected ST-LINK serial not established")
    option_text = command(programmer, [*connection, "-ob", "displ"],
                          folder, "option-bytes")
    original = option_fields(BASELINE.read_text(encoding="utf-8"))
    current = option_fields(option_text)
    if any(key not in original or key not in current
           or original[key] != current[key] for key in OPTION_NAMES):
        raise RuntimeError("Option-byte baseline differs or is incomplete")
    cpuid = read_words(programmer, folder, "cpuid", 0xE000_ED00, 1)
    if cpuid != [CPUID]:
        raise RuntimeError("Cortex-M33 r0p4 CPUID mismatch")


def expect(condition, message):
    if not condition:
        raise RuntimeError(message)


def accept_fault(name, symbols, record, user, frame,
                 sentinel, icsr, scb, far, cpuid):
    mem = name.startswith("002")
    enabled = name.endswith("enabled")
    handler = (4 if mem else 6) if enabled else 3
    syndrome = 0x82 if mem else 0x10000
    forced = 0 if enabled else 0x40000000
    base = (0x50000 if enabled else 0x40000) if mem else (
        0x50000 if enabled else 0x10000)
    active = {3: 4, 4: 1, 6: 8}[handler]
    mode = {"001-enabled": 1, "001-disabled": 2,
            "002-enabled": 3, "002-disabled": 4}[name]
    expect(len(record) == 61 and record[0:8] ==
           [1, 4, mode, 0, 0, 0x20003000, 0x800, 0],
           "Status, phase or startup")
    expect(record[8:18] == [5, 0x44, 0, 0x08000006,
           0x08001FE1, 0x20001003, 0x20001FE1,
           0x20002001, 0x20002FE1, 0], "MPU state")
    expect(record[18:20] == [0, base]
           and record[22:24] == [0, 0],
           "SHCSR configuration or sticky-status clearing")
    expect(record[24] == symbols["faulting_instruction"]
           and record[27:30] == [symbols["positive_operation"],
               symbols["unexpected_continuation"], SENTINEL],
           "Linked sites or initial protected sentinel")
    expect(record[25:27] == ([0xF8DC, 0x6000] if mem
                                else [0xDE42, 0]),
           "Stimulus encoding")
    expect(record[30:33] == [SENTINEL, handler, 1],
           "Protected sentinel or handler context")
    expect(record[33:40] == [0x20003000, 0x20003000,
           0x20001FE0, 0xFFFFFFBC, 0, 0, 0],
           "Entry stack, EXC_RETURN, priority masks")
    expect(record[40] & 0x1ff == handler
           and record[41] & 0x0007000f == base | active
           and record[42:44] == [syndrome, forced],
           "Internal ICSR/SHCSR or fault syndrome")
    expect(record[46] == 1 and frame is not None
           and len(frame) == 8 and record[47:55] == frame,
           "Basic frame or direct-frame equality")
    expect(frame[0:3] == [3, 0, 0x20002000]
           and frame[6] == symbols["faulting_instruction"]
           and frame[7] & 0x010003ff == 0x01000000,
           "Interrupted Thread origin and Thumb frame")
    expect(record[55:61] ==
           [1, 0, WORKING_VALUE, LOAD_SENTINEL, 0, 0],
           "Progress, load sentinel, or harness failure")
    expect(user == [WORKING_VALUE, 1, 0, LOAD_SENTINEL, 0]
           and sentinel == SENTINEL and cpuid == CPUID,
           "External user record, sentinel, or CPUID")
    expect(icsr & 0x1ff == handler and
           scb[0] & 0x0007000f == base | active and
           scb[1:3] == [syndrome, forced],
           "Independent ICSR/SHCSR/CFSR/HFSR")
    expect(record[40] & 0x1ff == icsr & 0x1ff
           and record[41] & 0x0007000f == scb[0] & 0x0007000f
           and record[42:44] == scb[1:3],
           "Internal and external relevant SCB fields")
    if mem:
        expect(record[44] == symbols["protected_sentinel"]
               and far[0] == symbols["protected_sentinel"],
               "Valid MMFAR differs from prohibited address")
    # Invalid FAR contents are retained but have no fixed value.
    expect(symbols["unexpected_continuation"] ==
           symbols["faulting_instruction"] + (4 if mem else 2),
           "Unexpected continuation displacement")


def observation_regions(name, symbols, capture):
    return [
        ("supervisor", symbols["flt_results"], capture["record"]),
        ("user", symbols["mpu_work"], capture["user"]),
        ("physical_psp_frame", 0x20001FE0, capture["frame"]),
        ("sentinel", symbols["protected_sentinel"],
         [capture["sentinel"]]),
        ("icsr", 0xE000ED04, [capture["icsr"]]),
        ("scb", 0xE000ED24, capture["scb"]),
        ("far", 0xE000ED34, capture["far"]),
        ("cpuid", 0xE000ED00, [capture["cpuid"]]),
    ]


def observation_field(name, region, index):
    if region == "scb":
        return ("SHCSR", "CFSR", "HFSR")[index]
    if region == "far":
        return ("MMFAR", "BFAR")[index]
    if region == "physical_psp_frame":
        return ("R0", "R1", "R2", "R3", "R12", "LR",
                "PC", "xPSR")[index]
    return f"word{index:02d}"


def difference_class(name, region, index, first, second):
    if region == "supervisor":
        if index in (20, 21, 45, 50, 51, 52):
            return "incidental; each run evaluated separately"
        if index == 44 and name.startswith("001"):
            return "invalid MMFAR; raw value retained"
        if index == 54 and (first ^ second) & 0x010003ff == 0:
            return "incidental stacked flags"
        if index == 40 and (first ^ second) & 0x1ff == 0:
            return "incidental ICSR bits"
        if index == 41 and (first ^ second) & 0x0007000f == 0:
            return "incidental SHCSR bits"
    if region == "far" and (index == 1 or name.startswith("001")):
        return "invalid FAR; raw value retained"
    if region == "icsr" and (first ^ second) & 0x1ff == 0:
        return "incidental ICSR bits"
    if region == "scb" and index == 0:
        if (first ^ second) & 0x0007000f == 0:
            return "incidental SHCSR bits"
    if region == "physical_psp_frame":
        if index in (3, 4, 5):
            return "incidental; each run evaluated separately"
        if index == 7 and (first ^ second) & 0x010003ff == 0:
            return "incidental flags"
    return "acceptance-relevant; each run evaluated separately"


def compare_runs(name, symbols, first, second):
    left = observation_regions(name, symbols, first)
    right = observation_regions(name, symbols, second)
    expect(len(left) == len(right), "Repeat region count differs")
    result = {}
    for (label, base, a), (other, other_base, b) in zip(left, right):
        expect(label == other and base == other_base and len(a) == len(b),
               f"Repeat region shape differs: {label}")
        differences = [
            {"address": f"0x{base + 4 * index:08X}",
             "offset_bytes": 4 * index,
             "field": observation_field(name, label, index),
             "run_1": f"0x{old:08X}", "run_2": f"0x{new:08X}",
             "classification": difference_class(name, label, index,
                                                   old, new)}
            for index, (old, new) in enumerate(zip(a, b)) if old != new
        ]
        result[label] = {"words": len(a), "differences": differences}
    return result


def collect(programmer, manifest, name, folder, led):
    symbols = manifest["configurations"][name]["symbols"]
    record = read_words(programmer, folder, "supervisor-record",
                        symbols["flt_results"], 61)
    user = read_words(programmer, folder, "user-record",
                      symbols["mpu_work"], 5)
    frame = read_words(programmer, folder, "physical-frame",
                       0x20001FE0, 8)
    sentinel = read_words(programmer, folder, "sentinel",
                          symbols["protected_sentinel"], 1)[0]
    icsr = read_words(programmer, folder, "icsr", 0xE000ED04, 1)[0]
    scb = read_words(programmer, folder, "scb", 0xE000ED24, 3)
    far = read_words(programmer, folder, "far", 0xE000ED34, 2)
    cpuid = read_words(programmer, folder, "cpuid",
                       0xE000ED00, 1)[0]
    accept_fault(name, symbols, record, user, frame, sentinel,
                 icsr, scb, far, cpuid)
    expect(led == "three", "Operator LED observation differs")
    return {
        "configuration": name, "result": "PROVISIONAL PASS",
        "led": led, "record_words": len(record),
        "user_words": len(user), "direct_frame_words": len(frame),
        "record": record, "user": user, "frame": frame,
        "sentinel": sentinel, "icsr": icsr, "scb": scb,
        "far": far, "cpuid": cpuid,
    }

def readback(programmer, manifest_path, manifest, name, folder):
    folder.mkdir(parents=True, exist_ok=False)
    image = manifest_path.parent / name / "image.bin"
    expected = manifest["configurations"][name]["image"]
    if image.stat().st_size != expected["bytes"] or sha(image) != expected["sha256"]:
        raise RuntimeError("Reviewed programming image changed")
    upload = folder / "physical-readback.bin"
    command(programmer, [*HOTPLUG, "--upload", "0x08000000",
                         str(expected["bytes"]), upload],
            folder, "upload")
    if not upload.is_file() or upload.read_bytes() != image.read_bytes():
        raise RuntimeError("Physical Flash readback differs from image")
    (folder / "comparison.json").write_text(json.dumps({
        "result": "PASS", "bytes": expected["bytes"],
        "sha256": sha(upload), "utc": utc(),
    }, indent=2) + "\n", encoding="utf-8")


def evidence_identity(manifest_path, reference_path, manifest):
    return {
        "manifest_sha256": sha(manifest_path),
        "reference_manifest_sha256": (
            sha(reference_path) if reference_path else None),
        "images": {
            name: dict(manifest["configurations"][name]["image"])
            for name in CONFIGS
        },
    }


def validate_saved_run(folder, name, symbols):
    path = folder / "decoded.json"
    expect(path.is_file(), f"Missing accepted execution: {folder}")
    capture = json.loads(path.read_text())
    expect(capture.get("configuration") == name
           and capture.get("result") == "PROVISIONAL PASS",
           f"Invalid saved execution identity: {folder}")
    transcript_names = {
        "supervisor": "supervisor-record", "user": "user-record",
        "physical_psp_frame": "physical-frame",
        "sentinel": "sentinel", "icsr": "icsr", "scb": "scb",
        "far": "far", "cpuid": "cpuid",
    }
    for label, address, expected in observation_regions(
            name, symbols, capture):
        transcript = folder / f"{transcript_names[label]}.txt"
        expect(transcript.is_file(),
               f"Incomplete saved raw evidence: {transcript}")
        raw = transcript.read_text()
        expect(re.search(r"^exit=0$", raw, re.MULTILINE),
               f"Failed saved programmer command: {transcript}")
        observed = parse_words(raw, address, len(expected))
        expect(observed == expected,
               f"Saved raw/decoded evidence differs: {transcript}")
    accept_fault(name, symbols, capture["record"], capture["user"],
                 capture["frame"], capture["sentinel"],
                 capture["icsr"], capture["scb"], capture["far"],
                 capture["cpuid"])
    expect(capture["led"] == "three",
           f"Saved LED observation mismatch: {folder}")
    return capture

def validate_completed(output, manifest, name):
    symbols = manifest["configurations"][name]["symbols"]
    for number in (1, 2):
        validate_saved_run(output / name / f"run-{number}",
                           name, symbols)
    comparison = output / name / "final-readback" / "comparison.json"
    expect(comparison.is_file(),
           f"Cannot resume past {name} without Flash readback")
    observed = json.loads(comparison.read_text())
    readback_file = output / name / "final-readback" / "physical-readback.bin"
    upload_log = output / name / "final-readback" / "upload.txt"
    expect(readback_file.is_file() and upload_log.is_file()
           and re.search(r"^exit=0$", upload_log.read_text(), re.MULTILINE),
           f"Incomplete saved Flash readback: {name}")
    expect(observed.get("result") == "PASS"
           and {key: observed.get(key) for key in ("bytes", "sha256")}
           == manifest["configurations"][name]["image"]
           and readback_file.stat().st_size == observed["bytes"]
           and sha(readback_file) == observed["sha256"],
           f"Saved Flash readback identity differs: {name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--build-only", action="store_true")
    mode.add_argument("--campaign", action="store_true")
    mode.add_argument("--evidence-only", action="store_true")
    parser.add_argument("--manifest", type=Path)
    parser.add_argument("--reference-manifest", type=Path)
    parser.add_argument("--programmer", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--select", default=",".join(CONFIGS))
    parser.add_argument("--resume", help="Configuration:run, e.g. 002-disabled:2")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()
    if args.build_only:
        from build import main as build_main
        sys.argv = [sys.argv[0]]
        if args.output:
            sys.argv += ["--output", str(args.output)]
        if args.reference_manifest:
            sys.argv += ["--reference-manifest",
                         str(args.reference_manifest)]
        build_main()
        return
    if args.manifest is None or args.programmer is None:
        parser.error("--manifest and --programmer are required")
    if args.campaign and args.reference_manifest is None:
        parser.error("campaign requires --reference-manifest")
    manifest_path = args.manifest.resolve()
    manifest_data = json.loads(manifest_path.read_text())
    scripts = manifest_data.get("campaign_scripts_sha256", {})
    if (scripts.get("runner.py") != sha(Path(__file__))
            or scripts.get("build.py")
            != sha(BOARD / "fault-escalation-campaign/build.py")):
        raise RuntimeError("Campaign scripts differ from build manifest")
    selected = args.select.split(",")
    if any(name not in CONFIGS for name in selected):
        parser.error("Unknown configuration in --select")
    if args.reference_manifest:
        reference = json.loads(args.reference_manifest.read_text())
        if (reference.get("campaign_scripts_sha256")
                != manifest_data["campaign_scripts_sha256"]):
            raise RuntimeError("Cross-host campaign script digest mismatch")
        for name in selected:
            ours = manifest_data["configurations"][name]
            theirs = reference["configurations"][name]
            for key in ("sources_sha256", "payload", "image"):
                if ours[key] != theirs[key]:
                    raise RuntimeError(f"Cross-host {key} mismatch: {name}")
    resume_name, resume_run = None, 1
    if args.resume:
        resume_name, number = args.resume.split(":", 1)
        resume_run = int(number)
        if resume_name not in selected or resume_run not in (1, 2):
            parser.error("Invalid --resume target")
        skipped = selected[:selected.index(resume_name)]
        selected = selected[selected.index(resume_name):]
    else:
        skipped = []
    output = (args.output or manifest_path.parent / "evidence").resolve()
    if args.dry_run:
        for name in selected:
            item = manifest_data["configurations"][name]
            symbols = item["symbols"]
            connection = HOTPLUG if args.evidence_only else UNDER_RESET
            print(name, "precheck", [str(args.programmer),
                  *connection])
            print(name, "option bytes", [str(args.programmer),
                  *connection, "-ob", "displ"])
            if args.campaign:
                print(name, "program", [str(args.programmer),
                      *UNDER_RESET, "-w",
                      str(manifest_path.parent / name / "image.bin"),
                      "0x08000000", "-v"])
            reads = [
                (symbols["flt_results"], 61),
                (symbols["mpu_work"], 5),
                (0x20001FE0, 8),
                (symbols["protected_sentinel"], 1),
                (0xE000ED04, 1), (0xE000ED24, 3),
                (0xE000ED34, 2), (0xE000ED00, 1),
            ]
            for address, count in reads:
                print(name, "read", [str(args.programmer), *HOTPLUG,
                      "-r32", f"0x{address:08X}", f"0x{count * 4:X}"])
            print(name, "upload", [str(args.programmer), *HOTPLUG,
                  "--upload", "0x08000000", item["image"]["bytes"],
                  "<readback.bin>"])
        return
    if output.exists() and not args.resume:
        raise RuntimeError("Evidence output exists; use a new directory")
    output.mkdir(parents=True, exist_ok=True)
    identity_path = output / "campaign-identity.json"
    identity = evidence_identity(manifest_path,
                                 args.reference_manifest.resolve()
                                 if args.reference_manifest else None,
                                 manifest_data)
    if args.resume:
        expect(identity_path.is_file()
               and json.loads(identity_path.read_text()) == identity,
               "Resume manifest or reviewed images differ")
    else:
        with identity_path.open("x", encoding="utf-8") as file:
            json.dump(identity, file, indent=2)
            file.write("\n")
    summary_path = output / "summary.json"
    previous_summary = (json.loads(summary_path.read_text())["runs"]
                        if args.resume and summary_path.is_file() else [])
    for name in skipped:
        expect(any(item.get("configuration") == name
                   and item.get("acceptance") == "PROVISIONAL PASS"
                   for item in previous_summary),
               f"Cannot resume past missing summary: {name}")
        validate_completed(output, manifest_data, name)
    if not args.programmer.is_file() or not os.access(args.programmer,
                                                     os.X_OK):
        raise RuntimeError("Configured programmer path is not executable")
    programmer = str(args.programmer.resolve())
    summary = [item for item in previous_summary
               if item["configuration"] in skipped]
    for name in selected:
        folder = output / name
        folder.mkdir(exist_ok=True)
        item = manifest_data["configurations"][name]
        first = resume_run if name == resume_name else 1
        if (folder / f"run-{first}").exists():
            raise RuntimeError(
                f"Refusing to overwrite existing execution: {name} run {first}"
            )
        prior_capture = (validate_saved_run(
            folder / "run-1", name, item["symbols"])
            if first == 2 else None)
        image = manifest_path.parent / name / "image.bin"
        if (image.stat().st_size != item["image"]["bytes"]
                or sha(image) != item["image"]["sha256"]):
            raise RuntimeError(f"Programming image mismatch: {name}")
        precheck = folder / "predeployment"
        if precheck.exists():
            precheck = folder / ("predeployment-" +
                                 datetime.now(timezone.utc).strftime(
                                     "%Y%m%dT%H%M%SZ"))
        baseline_check(programmer, precheck,
                       HOTPLUG if args.evidence_only else UNDER_RESET)
        already_programmed = (folder / "programming.txt").is_file()
        if already_programmed:
            expect("exit=0\n" in (folder / "programming.txt").read_text(),
                   f"Incomplete or failed programming transcript: {name}")
        if args.campaign and first == 1 and not already_programmed:
            print(name, item["image"], "at", image)
            phrase = f"PROGRAM {name} {item['image']['sha256'][:12]}"
            if input(f"Type {phrase} to authorize programming: ") != phrase:
                raise RuntimeError("Programming not authorized")
            command(programmer,
                    [*UNDER_RESET, "-w", image, "0x08000000", "-v"],
                    folder, "programming")
        else:
            readback(programmer, manifest_path, manifest_data, name,
                     folder / ("preexisting-flash-check-" +
                               datetime.now(timezone.utc).strftime(
                                   "%Y%m%dT%H%M%SZ")))
        captures = []
        if prior_capture is not None:
            captures.append(prior_capture)
        for number in range(first, 3):
            run_folder = folder / f"run-{number}"
            run_folder.mkdir(exist_ok=False)
            if input(f"{name} run {number}: press physical RESET, "
                     "wait for indication, then type RESET: ") != "RESET":
                raise RuntimeError("Physical RESET not confirmed")
            reset_confirmation = utc()
            led = input("LD1 observation (dark or three): ").strip()
            observed = {
                "reset_confirmation_recorded_utc": reset_confirmation,
                "led_observation_recorded_utc": utc(), "led": led,
            }
            (run_folder / "operator-observation.json").write_text(
                json.dumps(observed, indent=2) + "\n", encoding="utf-8")
            result = collect(programmer, manifest_data, name,
                             run_folder, led)
            result.update(observed)
            result["collection_completed_utc"] = utc()
            (run_folder / "decoded.json").write_text(
                json.dumps(result, indent=2) + "\n", encoding="utf-8")
            captures.append(result)
            print(name, number, result["result"])
        expect(len(captures) == 2,
               f"Two accepted physical executions required: {name}")
        repeat = compare_runs(name, item["symbols"],
                              captures[0], captures[1])
        readback(programmer, manifest_path, manifest_data,
                 name, folder / "final-readback")
        summary = [item for item in summary
                   if item["configuration"] != name]
        summary.append({"configuration": name, "runs": len(captures),
                        "observed_words_per_run": sum(
                            region["words"] for region in repeat.values()),
                        "repeat_comparison": repeat,
                        "physical_flash": "PASS",
                        "acceptance": "PROVISIONAL PASS"})
        summary_path.write_text(
            json.dumps({"utc": utc(), "runs": summary}, indent=2) + "\n",
            encoding="utf-8")
    print("Compact summary:", output / "summary.json")
    print("Complete raw command output:", output)


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        print(f"Campaign stopped: {error}", file=sys.stderr)
        raise
