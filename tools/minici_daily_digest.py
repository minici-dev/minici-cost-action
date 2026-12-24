#!/usr/bin/env python3
"""
MiniCI Automated Executive Telemetry & Alert Digest
Direct Delivery to raza.aamir01@gmail.com via authenticated Gmail CLI.
Queries Cloudflare D1 (minici-telemetry) for:
  1. Edge Errors & Unhandled 500s (Sentry-like tracking)
  2. Polar.sh Checkouts & Entitlements ($1 Starter, $10 Pro, $30 Team)
  3. Real Developer Traffic & Visitor Engagement
"""

import argparse
import datetime
import json
import os
import subprocess
import sys

RECIPIENT = "raza.aamir01@gmail.com"
D1_DB = "minici-telemetry"


def run_d1_query(sql: str):
    """Executes a SQL query against Cloudflare remote D1 and returns rows as list of dicts."""
    cmd = [
        "npx", "wrangler", "d1", "execute", D1_DB,
        "--remote", "--json",
        "--command", sql
    ]
    try:
        proc = subprocess.run(
            cmd,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            timeout=30,
            cwd="/Users/araza/personal/minici-cost-action"
        )
        if proc.returncode != 0:
            print(f"[WARN] D1 query failed: {proc.stderr}", file=sys.stderr)
            return []
        data = json.loads(proc.stdout)
        if isinstance(data, list) and len(data) > 0:
            return data[0].get("results", [])
        return []
    except Exception as e:
        print(f"[ERROR] Failed to execute D1 query: {e}", file=sys.stderr)
        return []


def collect_telemetry(hours: int = 24):
    cutoff_sec = int(datetime.datetime.now(datetime.timezone.utc).timestamp()) - (hours * 3600)

    # 1. Error tracking
    error_count_rows = run_d1_query(
        f"SELECT COUNT(*) as count FROM edge_error_logs WHERE timestamp > {cutoff_sec}"
    )
    error_count = error_count_rows[0].get("count", 0) if error_count_rows else 0

    recent_errors = run_d1_query(
        f"SELECT id, timestamp, path, method, status, error_message FROM edge_error_logs WHERE timestamp > {cutoff_sec} ORDER BY timestamp DESC LIMIT 10"
    )

    # 2. Traffic Analytics
    traffic_rows = run_d1_query(
        f"SELECT COUNT(*) as total_hits, COUNT(DISTINCT client_ip_hash) as unique_visitors FROM traffic_analytics WHERE timestamp > {cutoff_sec}"
    )
    total_hits = traffic_rows[0].get("total_hits", 0) if traffic_rows else 0
    unique_visitors = traffic_rows[0].get("unique_visitors", 0) if traffic_rows else 0

    top_pages = run_d1_query(
        f"SELECT path, COUNT(*) as hits FROM traffic_analytics WHERE timestamp > {cutoff_sec} GROUP BY path ORDER BY hits DESC LIMIT 8"
    )

    # 3. Entitlements & Polar Subscriptions
    entitlements = run_d1_query(
        "SELECT plan, status, COUNT(*) as count FROM cloud_entitlements GROUP BY plan, status"
    )

    recent_sales = run_d1_query(
        f"SELECT key_hint, plan, status, customer_email, created_at FROM cloud_entitlements WHERE created_at > {cutoff_sec} ORDER BY created_at DESC LIMIT 5"
    )

    # 4. Recent Alerts
    recent_alerts = run_d1_query(
        f"SELECT id, timestamp, alert_type, title, details FROM admin_alerts_log WHERE timestamp > {cutoff_sec} ORDER BY timestamp DESC LIMIT 5"
    )

    return {
        "hours": hours,
        "error_count": error_count,
        "recent_errors": recent_errors,
        "total_hits": total_hits,
        "unique_visitors": unique_visitors,
        "top_pages": top_pages,
        "entitlements": entitlements,
        "recent_sales": recent_sales,
        "recent_alerts": recent_alerts
    }


def format_digest_markdown(data: dict) -> str:
    now_str = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%d %H:%M UTC")
    hours = data["hours"]

    status_icon = "🟢 Healthy" if data["error_count"] == 0 else "🔴 Errors Detected"

    md = f"""# 🛡️ MiniCI Executive Telemetry & Alert Digest

**Report Date:** `{now_str}`  
**Period:** Past {hours} Hours  
**Platform Health:** **{status_icon}**

---

### 📊 Executive KPI Snapshot
- **Unique Visitors:** `{data['unique_visitors']}` developer sessions
- **Total Route Requests:** `{data['total_hits']}` hits
- **Edge Errors (500s):** `{data['error_count']}` issues
- **Active Paid Plans:** `{sum(r.get('count', 0) for r in data['entitlements'])}` active accounts

---

### 💰 Polar.sh Commercial & Quota Growth
| Plan Tier | Status | Active Count |
| :--- | :--- | :--- |
"""
    if data["entitlements"]:
        for r in data["entitlements"]:
            plan_name = r.get("plan", "starter").capitalize()
            status = r.get("status", "active")
            cnt = r.get("count", 0)
            md += f"| **{plan_name}** | `{status}` | **{cnt}** |\n"
    else:
        md += "| *No subscriptions recorded yet* | - | 0 |\n"

    if data["recent_sales"]:
        md += "\n**Recent Transactions / Syncs:**\n"
        for s in data["recent_sales"]:
            t_str = datetime.datetime.fromtimestamp(s.get("created_at", 0), tz=datetime.timezone.utc).strftime("%H:%M UTC")
            md += f"- `{t_str}`: **{s.get('plan','').upper()}** — `{s.get('customer_email') or 'anonymous'}` (Key: `{s.get('key_hint')}...`)\n"

    md += "\n---\n\n### 🌐 Top Traffic & Engagement Paths\n"
    if data["top_pages"]:
        md += "| Path | Page Hits |\n| :--- | :--- |\n"
        for p in data["top_pages"]:
            md += f"| `{p.get('path', '/')}` | **{p.get('hits', 0)}** |\n"
    else:
        md += "_No visitor traffic recorded in this period._\n"

    md += "\n---\n\n### 🚨 Error & Exception Tracking (Edge Sentry)\n"
    if data["recent_errors"]:
        for e in data["recent_errors"]:
            e_time = datetime.datetime.fromtimestamp(e.get("timestamp", 0), tz=datetime.timezone.utc).strftime("%H:%M UTC")
            md += f"- **[{e.get('status', 500)}]** `{e.get('method')} {e.get('path')}` at `{e_time}`: `{e.get('error_message')}`\n"
    else:
        md += "✅ **Zero unhandled exceptions or 500 errors recorded in the last 24 hours.**\n"

    md += f"""
---
_This automated briefing was compiled from Cloudflare D1 and delivered automatically to `{RECIPIENT}`._
"""
    return md


def send_email_digest(subject: str, markdown_body: str, recipient: str = RECIPIENT):
    """Sends the briefing directly to recipient using the authenticated Gmail CLI."""
    temp_file = "/tmp/minici_digest_tmp.md"
    with open(temp_file, "w", encoding="utf-8") as f:
        f.write(markdown_body)

    cmd = [
        "gmail", "mutate", "send",
        "--to", recipient,
        "--subject", subject,
        "--body-file", temp_file,
        "--md"
    ]
    try:
        proc = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=30)
        if os.path.exists(temp_file):
            os.remove(temp_file)
        if proc.returncode == 0:
            print(f"[OK] Digest successfully delivered to {recipient} (Output: {proc.stdout.strip()})")
            return True
        else:
            print(f"[ERROR] Failed to deliver digest: {proc.stderr}", file=sys.stderr)
            return False
    except Exception as e:
        print(f"[ERROR] Subprocess error during email dispatch: {e}", file=sys.stderr)
        return False


def main():
    parser = argparse.ArgumentParser(description="MiniCI Daily Telemetry & Alert Digest")
    parser.add_argument("--hours", type=int, default=24, help="Hours lookback (default 24)")
    parser.add_argument("--send", action="store_true", help="Send email to raza.aamir01@gmail.com")
    parser.add_argument("--dry-run", action="store_true", help="Print digest to stdout without emailing")
    args = parser.parse_args()

    data = collect_telemetry(hours=args.hours)
    report_md = format_digest_markdown(data)

    if args.dry_run:
        print(report_md)

    if args.send:
        subject = f"[MiniCI Daily Telemetry] 📊 {datetime.datetime.now(datetime.timezone.utc).strftime('%b %d, %Y')} Executive Health & Sales Briefing"
        success = send_email_digest(subject, report_md)
        if not success:
            sys.exit(1)


if __name__ == "__main__":
    main()
