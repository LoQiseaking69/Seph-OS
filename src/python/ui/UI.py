"""SephOS operations console (Tkinter prototype).

Talks to the loopback status service (src/python/services/status_service.py). Privileged
actions send the per-boot token from SEPHOS_STATUS_TOKEN_FILE; file reads are confined to the
service root server-side.
"""

import json
import os
import tkinter as tk

import requests

BASE = os.environ.get("SEPHOS_STATUS_URL", "http://127.0.0.1:3000")
TIMEOUT = 3


def _token_headers():
    path = os.environ.get("SEPHOS_STATUS_TOKEN_FILE", "/run/sephos/status.token")
    try:
        with open(path, "r", encoding="utf-8") as f:
            return {"X-SephOS-Token": f.read().strip()}
    except OSError:
        return {}


class SystemUI(tk.Tk):
    def __init__(self):
        super().__init__()
        self.title("SephOS Operations Interface")
        self.geometry("480x400")
        self.status_label = tk.Label(self, text="Fetching system status...", wraplength=440, justify=tk.LEFT)
        self.status_label.pack(pady=10)
        tk.Button(self, text="Refresh Status", command=self.update_status).pack(pady=6)
        tk.Button(self, text="Restart Services", command=self.restart_services).pack(pady=6)
        tk.Button(self, text="Check Memory", command=self.check_memory).pack(pady=6)
        frame = tk.Frame(self)
        frame.pack(pady=10, fill=tk.X)
        self.file_entry = tk.Entry(frame)
        self.file_entry.pack(side=tk.LEFT, expand=True, fill=tk.X)
        tk.Button(frame, text="Read File", command=self.read_file).pack(side=tk.LEFT)
        self.update_status()

    def _show(self, text):
        self.status_label.config(text=text)

    def update_status(self):
        try:
            r = requests.get(f"{BASE}/status", timeout=TIMEOUT)
            self._show(r.text if r.ok else f"Failed to retrieve status ({r.status_code})")
        except requests.exceptions.RequestException as e:
            self._show(f"Error: {e}")

    def restart_services(self):
        try:
            r = requests.post(f"{BASE}/restart_services", headers=_token_headers(), timeout=TIMEOUT)
            self._show(r.json().get("result", r.text) if r.ok else f"Refused ({r.status_code}): {r.text}")
        except requests.exceptions.RequestException as e:
            self._show(f"Error: {e}")

    def check_memory(self):
        try:
            r = requests.get(f"{BASE}/memory_usage", timeout=TIMEOUT)
            if r.ok:
                m = json.loads(r.text)
                self._show(f"Memory Usage: {m['used']} / {m['total']} kB")
            else:
                self._show("Failed to retrieve memory usage")
        except requests.exceptions.RequestException as e:
            self._show(f"Error: {e}")

    def read_file(self):
        try:
            r = requests.get(f"{BASE}/read_file", params={"path": self.file_entry.get()}, timeout=TIMEOUT)
            self._show(f"File Content: {r.text}" if r.ok else f"Refused ({r.status_code}): {r.text}")
        except requests.exceptions.RequestException as e:
            self._show(f"Error: {e}")


if __name__ == "__main__":
    SystemUI().mainloop()
