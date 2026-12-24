#!/usr/bin/env python3
"""
MiniCI Automated Executive Telemetry & Alert Digest
Direct Delivery to raza.aamir01@gmail.com via authenticated Gmail CLI.
Queries Cloudflare D1 (minici-telemetry) for:
  1. Edge Errors & Unhandled 500s (Sentry-like tracking)
  2. Polar.sh Checkouts & Entitlements ($1 Starter, $10 Pro, $30 Team)
  3. Real Developer Traffic, Geo-Location & Client Identity (Who is active & Where from)
  4. 1-Click Clickable Direct Management Hyperlinks (Cloudflare & Polar.sh)
"""

import argparse
import datetime
import json
import os
import subprocess
import sys

RECIPIENT = "raza.aamir01@gmail.com"
D1_DB = "minici-telemetry"
CLOUDFLARE_ACCOUNT_ID = "2900b0b6b1472784f80453b496311011"
CLOUDFLARE_D1_UUID = "bfffc09b-ea2c-4bf0-aba5-b5cad038a238"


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
            cwd=os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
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

    # 2. Traffic Analytics (Aggregated)
    traffic_rows = run_d1_query(
        f"SELECT COUNT(*) as total_hits, COUNT(DISTINCT client_ip_hash) as unique_visitors FROM traffic_analytics WHERE timestamp > {cutoff_sec}"
    )
    total_hits = traffic_rows[0].get("total_hits", 0) if traffic_rows else 0
    unique_visitors = traffic_rows[0].get("unique_visitors", 0) if traffic_rows else 0

    # 3. Who is active & Where they are active from
    active_sessions = run_d1_query(
        f"SELECT path, country, city, org, client_identity, COUNT(*) as hits "
        f"FROM traffic_analytics WHERE timestamp > {cutoff_sec} "
        f"GROUP BY path, country, city, org, client_identity ORDER BY hits DESC LIMIT 10"
    )

    # 4. Entitlements & Polar Subscriptions
    entitlements = run_d1_query(
        "SELECT plan, status, COUNT(*) as count FROM cloud_entitlements GROUP BY plan, status"
    )

    recent_sales = run_d1_query(
        f"SELECT key_hint, plan, status, customer_email, created_at FROM cloud_entitlements WHERE created_at > {cutoff_sec} ORDER BY created_at DESC LIMIT 5"
    )

    # 5. Recent Alerts
    recent_alerts = run_d1_query(
        f"SELECT id, timestamp, alert_type, title, details FROM admin_alerts_log WHERE timestamp > {cutoff_sec} ORDER BY timestamp DESC LIMIT 5"
    )

    return {
        "hours": hours,
        "error_count": error_count,
        "recent_errors": recent_errors,
        "total_hits": total_hits,
        "unique_visitors": unique_visitors,
        "active_sessions": active_sessions,
        "entitlements": entitlements,
        "recent_sales": recent_sales,
        "recent_alerts": recent_alerts
    }


def format_digest_markdown(data: dict) -> str:
    now_str = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%d %H:%M UTC")
    hours = data["hours"]

    status_icon = "🟢 Healthy" if data["error_count"] == 0 else "🔴 Issues Logged"

    cf_worker_url = f"https://dash.cloudflare.com/{CLOUDFLARE_ACCOUNT_ID}/workers/services/view/minici-cost-action/production"
    cf_d1_url = f"https://dash.cloudflare.com/{CLOUDFLARE_ACCOUNT_ID}/d1/databases/{CLOUDFLARE_D1_UUID}"
    polar_subs_url = "https://polar.sh/minici/subscriptions"
    polar_orders_url = "https://polar.sh/minici/orders"
    github_app_url = "https://github.com/apps/minici-ci-finops-bot"
    github_market_url = "https://github.com/marketplace/actions/minici-ci-cd-cost-breakdown-pr-diff-quota-receipt"

    md = f"""# 🛡️ MiniCI Executive Telemetry & Alert Digest

**Report Date:** `{now_str}`  
**Period:** Past {hours} Hours  
**Edge Health:** **{status_icon}**

---

### ⚡ Direct 1-Click Management Dashboards
- 🌐 **Cloudflare Production Worker:** [Open Worker Analytics & Logs &rarr;]({cf_worker_url})
- 🗄️ **Cloudflare D1 Database (`minici-telemetry`):** [Inspect Live D1 Tables &rarr;]({cf_d1_url})
- 💳 **Polar.sh Subscriptions:** [Manage Paid Customers &rarr;]({polar_subs_url})
- 🧾 **Polar.sh Transaction Receipts:** [Review Checkout Orders &rarr;]({polar_orders_url})
- 🤖 **GitHub App Workspace:** [Review Org App Installs &rarr;]({github_app_url})
- 📦 **GitHub Actions Marketplace:** [View Marketplace Listing &rarr;]({github_market_url})

---

### 📊 Executive KPI Snapshot
- **Unique Visitors:** `{data['unique_visitors']}` developer sessions
- **Total Route Requests:** `{data['total_hits']}` hits
- **Edge Errors (500s):** `{data['error_count']}` issues
- **Active Paid Entitlements:** `{sum(r.get('count', 0) for r in data['entitlements'])}` accounts

---

### 🌐 Who Is Active & Where From (Geo-Location & Identity)
| Target Route | Location (City, Country) | Client Environment | Network / ISP | Hits |
| :--- | :--- | :--- | :--- | :--- |
"""
    if data["active_sessions"]:
        for s in data["active_sessions"]:
            route = s.get("path", "/")
            city = s.get("city") or "Online"
            country = s.get("country") or "XX"
            loc = f"{city}, {country}" if city != "Online" else country
            client = s.get("client_identity") or "Web Browser"
            org = s.get("org") or "Direct Transit"
            hits = s.get("hits", 1)
            md += f"| `{route}` | **{loc}** | `{client}` | {org} | **{hits}** |\n"
    else:
        md += "| _No active sessions recorded in this period_ | - | - | - | 0 |\n"

    md += f"""
---

### 💰 Polar.sh Commercial Growth ($1 / $10 / $30 Quota Locks)
| Plan Tier | Status | Active Count | Quota Limit |
| :--- | :--- | :--- | :--- |
"""
    if data["entitlements"]:
        for r in data["entitlements"]:
            plan_name = r.get("plan", "starter").capitalize()
            status = r.get("status", "active")
            cnt = r.get("count", 0)
            quota = "3 Repos ($1/mo)" if plan_name == "Starter" else ("15 Repos ($10/mo)" if plan_name == "Pro" else "Unlimited ($30/mo)")
            md += f"| **{plan_name}** | `{status}` | **{cnt}** | `{quota}` |\n"
    else:
        md += "| *No subscriptions recorded yet* | - | 0 | - |\n"

    if data["recent_sales"]:
        md += "\n**Recent Commercial Syncs:**\n"
        for s in data["recent_sales"]:
            t_str = datetime.datetime.fromtimestamp(s.get("created_at", 0), tz=datetime.timezone.utc).strftime("%H:%M UTC")
            md += f"- `{t_str}`: **{s.get('plan','').upper()}** — `{s.get('customer_email') or 'anonymous'}` (Key: `{s.get('key_hint')}...`) &bull; [View Customer in Polar &rarr;]({polar_subs_url})\n"

    md += "\n---\n\n### 🚨 Error & Exception Tracking (Edge Sentry)\n"
    if data["recent_errors"]:
        for e in data["recent_errors"]:
            e_time = datetime.datetime.fromtimestamp(e.get("timestamp", 0), tz=datetime.timezone.utc).strftime("%H:%M UTC")
            md += f"- **[{e.get('status', 500)}]** `{e.get('method')} {e.get('path')}` at `{e_time}`: `{e.get('error_message')}`\n"
    else:
        md += "✅ **Zero unhandled exceptions or 500 errors recorded in the last 24 hours.**\n"

    md += f"""
---
_Delivered automatically to `{RECIPIENT}` &bull; Manage Cloudflare at [dash.cloudflare.com]({cf_worker_url}) &bull; Manage Polar at [polar.sh]({polar_subs_url})._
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
        subject = f"[MiniCI Daily Telemetry] 📊 {datetime.datetime.now(datetime.timezone.utc).strftime('%b %d, %Y')} Executive Health, Geo & Sales Briefing"
        success = send_email_digest(subject, report_md)
        if not success:
            sys.exit(1)


if __name__ == "__main__":
    main()
