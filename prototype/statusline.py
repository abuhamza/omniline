#!/usr/bin/env python3
"""agy status line (ccstatusline-style layout, extended for agy's payload)."""
import json
import os
import re
import subprocess
import sys

R = "\033[0m"
def col(n): return f"\033[{n}m"
CYAN, MAG, YEL, GRAY, GRN, RED, BLUE, WHITE = col(36), col(35), col(33), col(90), col(32), col(31), col(34), col(37)
SEP = f"{GRAY} | {R}"

def tok(n):
    n = int(n or 0)
    if n >= 1_000_000: return f"{n/1_000_000:.1f}M"
    if n >= 1000: return f"{n/1000:.1f}k"
    return str(n)

def dur(s):
    s = int(s or 0); d, s = divmod(s, 86400); h, s = divmod(s, 3600); m = s // 60
    return f"{d}d{h}h" if d else f"{h}h{m:02d}m" if h else f"{m}m"

def lvl(p): return GRN if p < 50 else YEL if p < 80 else RED

def git(cwd, *a):
    try:
        r = subprocess.run(["git", "-C", cwd, *a], capture_output=True, text=True, timeout=2)
        return r.stdout.strip() if r.returncode == 0 else ""
    except Exception:
        return ""

try:
    d = json.load(sys.stdin)
except Exception:
    print("statusline: bad input"); sys.exit(0)

cwd = (d.get("workspace") or {}).get("current_dir") or d.get("cwd") or os.getcwd()
model = d.get("model") or {}
cw = d.get("context_window") or {}
cu = cw.get("current_usage") or {}
name = model.get("display_name") or model.get("id") or "?"
size = cw.get("context_window_size") or 0
used = float(cw.get("used_percentage") or 0)
ctx_tok = (cu.get("input_tokens") or 0) + (cu.get("cache_read_input_tokens") or 0) + (cu.get("cache_creation_input_tokens") or 0)
if not ctx_tok and size: ctx_tok = int(size * used / 100)

# ---- Line 1: model | mode | agent state | ctx | git | tokens
l1 = [f"{CYAN}{name}{R}"]
mode = d.get("cycle_mode")
if mode or (d.get("sandbox") or {}).get("enabled"):
    bits = [b for b in (mode, "sandbox" if (d.get("sandbox") or {}).get("enabled") else None) if b]
    l1.append(f"{GRAY}{' · '.join(bits)}{R}")
state = d.get("agent_state")
if state and state != "idle":
    l1.append(f"{YEL}● {state}{R}")

branch = git(cwd, "rev-parse", "--abbrev-ref", "HEAD")
if branch:
    seg = f"{MAG}⎇ {branch}{R}"
    ab = git(cwd, "rev-list", "--left-right", "--count", "@{u}...HEAD").split()
    if len(ab) == 2:
        behind, ahead = ab
        if ahead != "0": seg += f" {GRN}↑{ahead}{R}"
        if behind != "0": seg += f" {RED}↓{behind}{R}"
    stat = git(cwd, "diff", "HEAD", "--shortstat")
    mi = re.search(r"(\d+) insertion", stat); md = re.search(r"(\d+) deletion", stat)
    if mi or md:
        seg += f" {YEL}(+{mi.group(1) if mi else 0},-{md.group(1) if md else 0}){R}"
    l1.append(seg)

l1.append(f"{BLUE}↓{tok(cw.get('total_input_tokens'))} ↑{tok(cw.get('total_output_tokens'))}{R}"
          + (f" {GRN}⚡{tok(cu.get('cache_read_input_tokens'))}{R}" if cu.get("cache_read_input_tokens") else ""))

# ---- Line 2: quotas | context bar
quota = d.get("quota") or {}
def q_seg(label, key):
    q = quota.get(key)
    if not q: return None
    u = (1 - float(q.get("remaining_fraction", 1))) * 100
    reset = q.get("reset_in_seconds") or 0
    warn = f"{RED}⚠ {R}" if u >= 90 else ""
    soon = f" {GRN}(resets soon){R}" if u >= 90 and reset < 1800 else ""
    return f"{warn}{WHITE}{label}{R} {lvl(u)}{u:.0f}%{R} {GRAY}↻{dur(reset)}{R}{soon}"

l2 = []
for label, key in (("G 5h", "gemini-5h"), ("G wk", "gemini-weekly"), ("3P 5h", "3p-5h"), ("3P wk", "3p-weekly")):
    s = q_seg(label, key)
    if s: l2.append(s)

w = 16; f = round(w * used / 100)
ctx = f"{BLUE}Context: [{lvl(used)}{'█' * f}{GRAY}{'░' * (w - f)}{BLUE}] {tok(ctx_tok)}/{tok(size)} ({used:.0f}%){R}"
if used >= 80 or d.get("exceeds_200k_tokens"):
    ctx += f" {RED}⚠ compact{R}"
l2.append(ctx)

# ---- Line 3: repo / worktree (only inside git)
out = [SEP.join(l1), SEP.join(l2)]
top = git(cwd, "rev-parse", "--show-toplevel")
if top:
    common = git(top, "rev-parse", "--path-format=absolute", "--git-common-dir")
    repo = os.path.basename(os.path.dirname(common)) if common.endswith(".git") else os.path.basename(top)
    if os.path.basename(top) != repo and common and os.path.realpath(os.path.dirname(common)) != os.path.realpath(top):
        out.append(f"{WHITE}{repo}{R} {GRAY}›{R} {MAG}worktree: {os.path.basename(top)}{R}")
    else:
        out.append(f"{WHITE}{repo}{R}")
print("\n".join(out))
