"""Run Windows development commands after both source replicas are synchronized."""

import argparse
import base64
import json
import os
from pathlib import Path
import subprocess
import sys
import time
import urllib.parse
import urllib.request
import xml.etree.ElementTree as xml


def sync_api(config, route, method="GET"):
    key = xml.parse(Path(config["syncthing_config"]).expanduser()).findtext("gui/apikey")
    if not key:
        raise RuntimeError("Syncthing API key is missing from the local configuration.")
    request = urllib.request.Request(
        config["syncthing_url"].rstrip("/") + "/rest/" + route,
        headers={"X-API-Key": key}, method=method,
    )
    with urllib.request.urlopen(request, timeout=20) as response:
        return json.load(response) if method == "GET" else None


def ssh_command(config, action):
    dispatcher = config["windows_dispatcher"].replace("'", "''")
    script = (
        '$ProgressPreference="SilentlyContinue"; '
        '[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); '
        '$OutputEncoding=[Console]::OutputEncoding; '
        f"& '{dispatcher}' -Action '{action}'; exit $LASTEXITCODE"
    )
    encoded = base64.b64encode(script.encode("utf-16le")).decode("ascii")
    command = "powershell.exe -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand " + encoded
    return [
        "ssh", "-o", "BatchMode=yes", "-o", "StrictHostKeyChecking=yes", "-o", "LogLevel=ERROR",
        config["ssh_host"], command,
    ]


def windows_status(config):
    result = subprocess.run(
        ssh_command(config, "sync-status"), capture_output=True, encoding="utf-8", errors="replace", timeout=90,
    )
    if result.returncode:
        raise RuntimeError(result.stderr.strip() or result.stdout.strip() or "Windows sync check failed.")
    return json.loads(result.stdout.lstrip("\ufeff").strip())


def wait_for_source(config, repo):
    folder_id = urllib.parse.quote(config["folder_id"], safe="")
    folder = sync_api(config, "config/folders/" + folder_id)
    if Path(folder["path"]).resolve() != repo:
        raise RuntimeError("The configured sync folder does not match this checkout.")
    if folder["paused"] or folder["type"] != "sendreceive":
        raise RuntimeError("The Mac source folder must be active and Send & Receive.")

    print("Waiting for Mac and Windows source sync...", flush=True)
    sync_api(config, "db/scan?folder=" + folder_id, "POST")
    deadline = time.monotonic() + config.get("sync_timeout_seconds", 180)
    stable = 0
    while time.monotonic() < deadline:
        remote = windows_status(config)
        local = sync_api(config, "db/status?folder=" + folder_id)
        errors = sync_api(config, "folder/errors?folder=" + folder_id).get("errors", [])
        connections = sync_api(config, "system/connections")["connections"]
        connected = connections.get(config["windows_device"], {}).get("connected", False)
        completion = sync_api(
            config, "db/completion?folder=" + folder_id + "&device=" + config["windows_device"],
        )
        if local.get("errors") or errors or remote.get("errors"):
            raise RuntimeError("Syncthing reports source errors; resolve them before running native commands.")
        ready = (
            connected and remote["connected"] and not remote["paused"] and remote["type"] == "sendreceive"
            and local["state"] == "idle" and remote["state"] == "idle"
            and local["needTotalItems"] == 0 and remote["needTotalItems"] == 0
            and local.get("receiveOnlyTotalItems", 0) == 0
            and completion["completion"] == 100 and remote["completionForMac"] == 100
            and completion.get("remoteState") == "valid" and remote["remoteState"] == "valid"
        )
        stable = stable + 1 if ready else 0
        if stable >= 2:
            print("Source synchronized on both machines.", flush=True)
            return
        time.sleep(1)
    raise RuntimeError("Source sync timed out; no native command started. Check both Syncthing services and LAN.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("check", "build", "test", "run", "sync"))
    args = parser.parse_args()
    config_path = Path(os.environ.get("FATOMIC_DEV_CONFIG", "~/.config/fatomic/dev.json")).expanduser()
    if not config_path.is_file():
        raise RuntimeError(f"Missing local profile: {config_path}. Read docs/operations/cross_machine_development.md.")
    config = json.loads(config_path.read_text())
    required = ("ssh_host", "windows_dispatcher", "syncthing_config", "syncthing_url", "windows_device", "folder_id")
    if any(not config.get(key) for key in required):
        raise RuntimeError("The local development profile is incomplete.")
    repo = Path(__file__).resolve().parents[1]
    wait_for_source(config, repo)
    if args.action == "sync":
        return 0
    print(f"Running Windows {args.action}...", flush=True)
    return subprocess.run(ssh_command(config, args.action)).returncode


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        print("\nRemote session interrupted; inspect Windows before assuming its processes stopped.", file=sys.stderr)
        sys.exit(130)
    except (RuntimeError, OSError, ValueError, KeyError, xml.ParseError, subprocess.TimeoutExpired) as error:
        print(f"dev: {error}", file=sys.stderr)
        sys.exit(1)
