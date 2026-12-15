"""Isolated input timing fixture. Only render local widgets on the test X server."""
import tkinter as tk

root = tk.Tk()
root.overrideredirect(True)
root.geometry("1000x1000+0+0")
fields = []
for y in (200, 350, 500):
    entry = tk.Entry(root)
    entry.place(x=180, y=y-25, width=640, height=50)
    fields.append(entry)


def submit():
    ok = [e.get() for e in fields] == ["Ada", "Berlin", "2026"]
    for e in fields:
        e.delete(0, tk.END)
    print("form" if ok else "invalid", flush=True)


tk.Button(root, text="Submit", command=submit).place(x=650, y=700, width=200, height=100)
tk.Button(root, text="Next", command=lambda: print("next", flush=True)).place(
    x=150, y=700, width=200, height=100
)
root.update()
root.focus_force()
print("ready", flush=True)
root.after(90000, root.destroy)
root.mainloop()
