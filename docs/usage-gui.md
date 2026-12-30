# Using the desktop app (Windows 10/11)

Start **RV RSMF** from the Start menu (installer) or double-click `rv-rsmf-gui.exe` (portable zip).
No installation of other software is required; the app also runs on virtual machines without a graphics
driver (software rendering).

![Main window](images/gui-main.png)

## How to use (in-app help)

The **How to use** button at the right of the top bar opens the conversion guide in the window. It shows the steps, the fields and buttons in form order, and where the run writes its outputs. Hover over a control to read its description. An asterisk marks the required evidence, hash selection and output folder. A case supplies the output folder automatically. The preview highlights time zone or date order when it needs a value.

Click **Close** or press Escape to close the panel. **Open the guide** opens the installed quick guide in the interface language when the file is available. The next run includes help actions already taken (`ui_help_opened`, `ui_help_guide_opened`, `ui_help_closed`) in its audit log.

```mermaid
flowchart LR
    A["Open help"] --> B["Read steps, controls and outputs"]
    B --> C["Open the installed guide"]
    B --> D["Return to the form"]
```

Folder scans skip symbolic links, junctions and special files. The warning and the statistics report show the count. The app lists up to three examples and `audit.jsonl` records every skipped entry. While a run is in progress the window ignores dropped files and folders and displays a notice. If the worker stops unexpectedly, the app marks the run as failed. Its folder is incomplete.

## Workflow

```mermaid
flowchart TD
    A["1 · Evidence<br/>Add files… / Add folder… / drag & drop / type a path"] --> B
    B["2 · Hash algorithms<br/>tick 1 or 2 (a third box is disabled)"] --> C
    C["3 · Reports<br/>language · output folder · examiner · case ID"] --> D
    D["Start review"] --> E{"Running"}
    E -->|progress bar, elapsed, remaining| E
    E -->|Cancel| F["Partial reports + run_cancelled in the log"]
    E -->|done| G["Open report · Open log folder"]
```

## The window

| Area | What it does |
| --- | --- |
| **1. Evidence** | *Add files…* and *Add folder…* open the Windows pickers. You can also drag files or folders onto the window (or onto the `rv-rsmf-gui.exe` icon before it starts), or paste a path and press Enter. *Include subfolders* is on by default. Remove an entry with **x**. |
| **2. Hash algorithms** | Tick one or two. When two are ticked, the others are disabled; you cannot untick the last one. |
| **3. Reports** | Language (English, Español, Français, or all three; the interface language until you choose), output folder (never inside an evidence folder), examiner name (defaults to your Windows user), optional case ID. |
| **Chat export** (in section 1) | How the exports are read, as in `rv-rsmf preview` and `convert`: *Source* (detected, or forced), *Device time zone* (required for WhatsApp and CSV), *Date order* (required when every date can be read both ways), *Custodian*, *CSV profile* and *CSV mapping file* (shown for CSV inputs) and *Platform name*. **Preview** reads the exports with these settings without writing anything; a setting the preview says is needed is framed in amber and marked *required*. |
| **4. Trust** | *Custody form* (Colombia / France), *Trusted timestamp*: *Request it (sends only a hash to the server below)*, on by default; *TSA address* can be edited, and *Signing certificate (.p12/.pfx)* with *Browse…* to pick your `.p12`/`.pfx`, and its password (kept in memory only, never logged), so every PDF is signed. |
| **Interface language** | Top-right selector: English, Español, Français. Changes every label immediately; independent of the report language. |
| **Start review / Cancel** | Start is enabled once evidence is added. During a run the settings are locked and the button becomes *Cancel*. Closing the window during a run also cancels it: the window stays until the partial reports and the audit log are complete (a pending timestamp request can take up to 15 seconds, and a file on a storage device that does not answer, longer). If the run itself fails or the case log cannot be completed, the error is shown and you close the window again. If cancellation stops the rv-hashinv intake, the rv-hashinv run is left unfinished (its audit log has no `run_finished`), and rv-rsmf shows the error before its own audit log starts. |
| **Progress** | Bar by bytes processed, `files done / total`, elapsed time (always moving) and estimated time remaining. The file being read is shown below. |
| **Result** | Counts by severity, each high- and medium-severity finding with its file, the timestamp state and the log folder. Errors and high or medium findings of the RV HashInv intake are listed above them, also when the run itself fails: open the hash report. **Open report** (statistics page in your language) and **Open log folder**. |

## Case folder

Fill **Case folder** in section 1 to work inside a shared case folder (see [case-folder.md](case-folder.md)).
For a new folder, also fill **Case ID** (and the custody form's jurisdiction): they are written once to
`case.json`. While a case folder is set, the **Output folder** shows `<case>/runs/rv-rsmf/<RUN-ID>` and cannot
be edited, and you may start without adding evidence (every registered item is examined). After the run, the
result panel lists the **evidence id** of every item (E0001…) and its status (registered, verified, mismatch, not in
registry). The change is audited as `ui_case_dir_changed`.

RV Hub opens the app with the case folder already filled: `rv-rsmf-gui.exe --case-dir <CASE> [FILES...]` (or
`--case-dir=<CASE>`). The audit log then starts with `ui_case_dir_from_launcher` (the path and `at_utc`); a
`--case-dir` without a folder is ignored, shown in the window and logged as `ui_launch_argument_ignored`.

## What the GUI records

Your choices are part of the evidence record. Before the run starts, the GUI writes them to the audit log:

| Action | Logged as |
| --- | --- |
| Add / remove evidence | `ui_input_added`, `ui_input_removed` |
| Change hash selection | `ui_hash_selection_changed` |
| Change language / subfolders | `ui_language_changed`, `ui_recursive_changed` |
| Opened by RV Hub with `--case-dir` | `ui_case_dir_from_launcher`, `ui_case_dir_changed` (or `ui_launch_argument_ignored`) |
| Press Start | `ui_start_clicked` (final settings) |
| Press Cancel | `item_cancelled` if interrupted mid-file, `run_cancelled` if hashing or conversion was interrupted, then `run_finished` on successful completion of the reports and log |
| Close the window during a run | `item_cancelled` if interrupted mid-file, `run_cancelled` if hashing or conversion was interrupted, then `run_finished` on successful completion of the reports and log |

Errors during the run appear under **Warnings** and in the log as `item_error`.
Validation messages shown *before* a run (e.g. "Add at least one file or folder") are not logged, because no run — and
therefore no log — exists yet.

## Same results as the command line

The GUI calls the same engine as `rv-rsmf convert`. A GUI run with the same evidence, algorithms and language gives
identical hashes and findings; `environment.json` records `"frontend": "gui"` and the settings used.
