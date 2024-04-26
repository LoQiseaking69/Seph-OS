import tkinter as tk
import requests
import json

class SystemUI(tk.Tk):
    def __init__(self):
        super().__init__()
        self.title('SephOS Operations Interface')
        self.geometry('400x400')  # Increased size for additional buttons

        # Status label to display system status
        self.status_label = tk.Label(self, text="Fetching System Status...")
        self.status_label.pack(pady=10)

        # Refresh status button
        self.refresh_button = tk.Button(self, text="Refresh Status", command=self.update_status)
        self.refresh_button.pack(pady=10)

        # Restart services button
        self.restart_button = tk.Button(self, text="Restart Services", command=self.restart_services)
        self.restart_button.pack(pady=10)

        # Check memory usage button
        self.memory_button = tk.Button(self, text="Check Memory", command=self.check_memory)
        self.memory_button.pack(pady=10)

        # File management
        self.file_frame = tk.Frame(self)
        self.file_frame.pack(pady=10, fill=tk.X)

        self.file_entry = tk.Entry(self.file_frame)
        self.file_entry.pack(side=tk.LEFT, expand=True, fill=tk.X)
        
        self.read_file_button = tk.Button(self.file_frame, text="Read File", command=self.read_file)
        self.read_file_button.pack(side=tk.LEFT)

        # Initial status update
        self.update_status()

    def update_status(self):
        try:
            response = requests.get("http://127.0.0.1:3000/status")
            if response.status_code == 200:
                self.status_label.config(text=response.text)
            else:
                self.status_label.config(text="Failed to retrieve status")
        except requests.exceptions.RequestException as e:
            self.status_label.config(text=f"Error: {str(e)}")

    def restart_services(self):
        try:
            response = requests.post("http://127.0.0.1:3000/restart_services")
            self.status_label.config(text="Services restarted successfully" if response.status_code == 200 else "Failed to restart services")
        except requests.exceptions.RequestException as e:
            self.status_label.config(text=f"Error: {str(e)}")

    def check_memory(self):
        try:
            response = requests.get("http://127.0.0.1:3000/memory_usage")
            if response.status_code == 200:
                memory_info = json.loads(response.text)
                self.status_label.config(text=f"Memory Usage: {memory_info['used']} / {memory_info['total']}")
            else:
                self.status_label.config(text="Failed to retrieve memory usage")
        except requests.exceptions.RequestException as e:
            self.status_label.config(text=f"Error: {str(e)}")

    def read_file(self):
        file_path = self.file_entry.get()
        try:
            response = requests.get(f"http://127.0.0.1:3000/read_file?path={file_path}")
            if response.status_code == 200:
                content = response.text
                self.status_label.config(text=f"File Content: {content}")
            else:
                self.status_label.config(text="Failed to read file")
        except requests.exceptions.RequestException as e:
            self.status_label.config(text=f"Error: {str(e)}")

if __name__ == "__main__":
    app = SystemUI()
    app.mainloop()
