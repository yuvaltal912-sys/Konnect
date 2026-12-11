# Konnect MCP API migrations

Konnect's tool schemas are public API. This file records intentional argument
removals, default changes and the supported replacement workflow.


## Unreleased: length tuning like KiCad's Tune Length (Row TN, fastroute x23-tn)

`route_specctra_dsn` (fastroute) needs build x23-tn (`C** + BR1 + W8P + GS + ZR3 + TN`). No
argument changes; the gates and the rank key do not change.

- **A new candidate switch, `--x.serpentine`**, sent on every pass (routing passes and the Tune
  pass), so `engine.switches` lists it after `--x.par_via_each_a=0.8975`, and the probe refuses
  x22 by name. With it a pair's skew and a length group's nets are tuned with one regular
  serpentine of equal 45-degree chamfered bumps on one long straight segment (a pair's on its
  coupled run, away from the partner) instead of single bumps on short pieces; the older bumps
  only take what the serpentines leave. Design: `docs/TN_DESIGN.md` in the fastroute source.
- **`engine.candidate`** reads `C** + BR1 + W8P + GS + ZR3 + TN`.
- A result's lengths, gates and fields are as before; only the copper of tuned nets differs.

## Unreleased: track widths in the full flow (Row TW)

**Additive; nothing removed or renamed.** Design: `docs/TRACK_WIDTH_PLAN_DESIGN.md`.

- `run_full_flow`: `approve` and `answer` take `track_widths`: `"as_proposed"`, `"skip"`, or a
  map of net to current in A (above 0, at most 100). Gate A's body has `track_widths` (the
  width plan: `sized`, `not_sized`, `classes`, `signals`, `differential_pairs`, `to_record`,
  `copper`, `notes`, `written_to`) and asks `track_widths` when routing runs and the plan
  proposes a current. A map naming a net with no pad, a net whose current the design intent
  records, or two nets of one rail with two values is refused. A new live step L5 ("Track
  widths recorded") writes the confirmed currents with `set_design_intent` (`rails` and/or
  `currents`) before the export. F4's counts gain `trace_current` (`status`, `nets`,
  `errors`, `warnings`) from `audit_trace_current`; its file is `trace-current.json`.
- `export_specctra_dsn` with `widths_from_intent` (the default): a widened or already wide
  enough net whose class via cannot carry its current gets a 0.8/0.4 mm via, never a
  smaller one, and not on a net with locked vias. Its `intent_widths` rows may carry
  `via_from_mm`, `via_to_mm`, `vias_per_layer_change` and `via_kept_reason`. A board whose
  supplies need no new via exports exactly as before.

## Unreleased: effort `xh` is 22 minutes

A default change, no argument change. The `xh` routing budget of `route_specctra_dsn`
(fastroute), and so of `plan_convergent_placement`'s and `run_full_flow`'s routing calls at
`xh`, is 1320 s (22 minutes) per board, down from 2400 s. The owner's choice (2026-11-27): on a
40-minute search on one of his boards, the best run was found at about 20 minutes and nothing
better came after it. `fast`, `m` and `h` are unchanged.
## Unreleased: `run_full_flow`, placement to routing in one tracked job (Row FF)

**A new tool and two additive changes; nothing removed or renamed.**

- `run_full_flow` (toolset `integration`, live KiCad only): one tracked job on the job
  module. Forms: start (`board`, optional `effort`, `placement_effort`,
  `fastroute_path`, `steps`, `approve`), report (`run_id`, `wait_s` 0 to 600), answer
  (`run_id`, `answer`, `expected_plan_revision`), resume (`run_id`, `resume: true`)
  and abandon (`run_id`, `abandon: true`). A mix of two forms is refused. Its record is
  `<state>/full-flow/<run_id>/flow.json`; its legs are runs of kind `full-flow-legs`.
- `plan_pours` takes `pour_roles`: `"as_named"`, or a map of net to `ground`, `power`
  or `not_a_supply`. A net it names has the source `user` in `nets`. A role against a
  design-intent rail, or a net with no pad, is refused. Without it nothing changes.
- `route_specctra_dsn` (fastroute): the next step that gives the length rules keeps its
  `manual` line and now also carries `tool: "create_custom_drc_rule"` and `arguments:
  {board, rules, replace_existing: true}`, so a caller can run it without reading the
  prose. `plan_convergent_placement` refuses a board that has an open full flow.
## Unreleased: `delete_all_routing`'s apply checkpoints first (Row BS, follow-up)

**Additive.** `delete_all_routing` with `dry_run: false` now gets the automatic
checkpoint of board safety (below): before it deletes, the project's saved files are
checkpointed (label `automatic: before delete_all_routing`), or an identical checkpoint
is reused, and the result carries `live_project`. A checkpoint that cannot be made (for
example a project over the checkpoint limits, 256 MB or 4096 files), or no
`<board>.kicad_pro`, refuses the apply (`plan_blocked`) and nothing is deleted; before,
the apply ran on any project. The checkpoint comes before the tool's own argument checks,
so such a refusal is reported before, say, a missing `expected_plan_revision`. As a
live-only tool it takes no checkpoint where KiCad does not hold the board or cannot be
seen to; it refuses there on its own. The preview (`dry_run` missing or `true`) is
unchanged: no checkpoint, no `live_project`. A result with `status: "noop"` (an apply on a
board with nothing to delete) gets a `live_project.summary` that says nothing changed and
offers no Undo, for every tool on the list.

## Unreleased: `delete_all_routing`, one call for all routing (Row DR)

**A new tool, nothing removed or renamed.** `delete_all_routing` (toolset `pcb_routing`,
live KiCad only) removes every track, arc and via from the open board in one KiCad undo
step. Before it, a board that `export_specctra_dsn` refused for unlocked routing needed one
`delete_trace` or `delete_via` call per item.

- `delete_all_routing(board)`: the preview (`dry_run`, default `true`) changes nothing.
  It returns `will_delete` (`total`, `tracks`, `arcs`, `vias`, `by_net` (at most 100 nets,
  largest first, with `nets_total`), `by_layer`, where a via's layer is its span, such as
  `F.Cu-B.Cu`), `kept_locked`, `never_touched` and `plan_revision`; `status` is `ready`
  or `noop`.
- `delete_all_routing(board, dry_run=false, expected_plan_revision=...)`: the apply.
  `expected_plan_revision` is required, and any change to the board since the preview,
  or a different `include_locked`, makes it `stale_target`; nothing is deleted. The
  apply reads the board back and returns `removed` (as `will_delete`), `routing_left`
  and `never_touched` (the linked objects KiCad may update with their tracks, before and
  after: teardrop zones, groups, generated tuning patterns). A planned item still on the
  board, a locked item gone, a new routing item or any other object changed is
  `mutation_outcome_uncertain` and names what differs. The board is not saved.
- `include_locked` (default `false`): locked tracks, arcs and vias, and routing held by a
  locked group (nested groups too), are kept unless it is `true`. `kept_locked` counts
  them (`held_only_by_locked_groups`) and lists in `export_will_refuse` the kept items
  `export_specctra_dsn` would still refuse (a group-only lock, locked arcs, blind or
  micro vias, vias that are not through vias, drills it cannot take, no net, zero-length
  tracks, a lock written the old way).
- Only top-level `segment`, `arc` and `via` items are sent to KiCad for deletion. Zones,
  footprints, graphics and text never are; KiCad itself may remove the teardrop zones,
  tuning patterns and routing-only groups that belong to deleted tracks, which
  `never_touched.kicad_updated` says (for example "KiCad removed 4 teardrop_zones with
  their tracks").

## Unreleased: board safety (Row BS)

**A behaviour change** for `route_specctra_dsn`, plus additive fields.

- **`route_specctra_dsn` (both engines) checks the board before it starts.** The
  board named in the DSN's manifest (`board_path`) must be open in KiCad's PCB
  editor, or the call refuses at once (`editor_unavailable`), before any search
  folder is made: "The board is not open in KiCad's PCB editor: open <board> and
  call again. Nothing was routed: …". A DSN with no readable manifest is not
  checked; the route refuses it with its own reason, as before. **Migration:** a
  caller that routes a saved board with no KiCad running (a bench, a smoke check)
  passes the new argument `require_live_board: false` (default `true`).
- **"Board not open" reads plainly everywhere.** When KiCad answers
  `GetOpenDocuments` with `AS_UNHANDLED` (no PCB editor at the endpoint), the
  shared classifier's message now starts with "the board is not open in KiCad's
  PCB editor: open <board> and call again", followed by KiCad's own answer; every
  tool built on it carries that message inside its own refusal. `AS_UNIMPLEMENTED`
  says Konnect cannot confirm the board is open. KiCad unreachable, where a live
  board is required (`board_source: "live"`, the route pre-flight), reads "KiCad
  cannot be reached, so Konnect cannot see <board> open in its PCB editor: start
  KiCad, open the board there and call again". Neither claims the board is
  closed. Error kinds and which calls refuse are unchanged; only message text
  changed.
- **`set_component_placements` and `apply_specctra_ses` checkpoint first** (and
  `delete_all_routing`'s apply, since the follow-up above). Before
  the tool runs, the project's saved files are checkpointed (`create_checkpoint`'s
  store, `reason` `automatic`, label `automatic: before <tool>`); a checkpoint whose
  files are exactly the saved files now, and whose stored copies still read back,
  is reused instead. **Refusals (`plan_blocked`, nothing changed):** no
  `<board>.kicad_pro` beside the board, or a checkpoint that cannot be made (for
  example a project over the checkpoint limits, 256 MB or 4096 files). A `board`
  that names no file is left to the tool's own refusal. `apply_specctra_ses` takes
  no checkpoint when KiCad answered that it does not hold the board, or could not
  be seen to hold it (unreachable, unable to list its boards): it refuses on its
  own then. New result field `live_project`: `summary`, `board`, `project`,
  `board_open_in_kicad` (`true`, `false` when KiCad answered without the board, or
  `null` when Konnect could not see or KiCad did not answer cleanly),
  `unsaved_changes_before_call` (the live board differed from its saved file;
  `null` when unknown), `checkpoint` (`checkpoint_id`, `created_utc`,
  `made_by_this_call`, `location`, `locks_present`) and `restore` (`tool`,
  `arguments`, `close_the_board_in_kicad_first` and `only_after_the_edit_is_saved`,
  both `null` when unknown). On a live board the way back is Edit > Undo; the
  checkpoint holds the saved files, so it matters once the edit is saved. On an
  error result the summary offers no way back (no change is known) unless the
  error's kind says the board may have changed (`mutation_outcome_uncertain`,
  `ipc_outcome_unknown`): then it says to inspect the board first. On a
  plain-text result the field comes as a second text block.

## Unreleased: project-rule writes while the board is open (Row RW)

Additive except where named. Nothing is removed or renamed.

- **`create_netclass` works while KiCad holds the board** (it refused before). It
  sends the change to KiCad's own copy of the project over IPC (`SetNetClasses`,
  merge), reads it back (`GetNetClasses`), then writes the same change to the
  `.kicad_pro`, so KiCad's next save keeps it. New result fields: `written_to`
  (`["project_file"]`, or `["kicad", "project_file"]`), `kicad` (`kicad_copy`
  `created`/`updated`, `read_back`, `board_nets_resync: at_next_drc_or_save`,
  `kicad_unsaved`, `board_setup_open`), `repaired_default_fields` when a Default was
  completed, and `warning` when KiCad's copy and the file differ. It needs KiCad
  10.0.7 or later: 10.0.1 to 10.0.6 leave a class written over IPC in a state their
  next save reads past the end of (`netclass.cpp:223`, fixed in 10.0.7), so an older
  KiCad is refused with the Board Setup steps. It also refuses, with nothing sent
  and nothing written, when KiCad does not list its classes, when only one of the
  two copies has the class (an unsaved change in KiCad), or when the schematic is
  open in a KiCad other than the one holding the board. When KiCad took the change
  but did not confirm it, or the file write failed after it, the refusal says what
  KiCad's copy may hold, and the file is not written.
  **Changed:** `clearance`, `trace_width`, `via_drill` and `via_diameter` must be
  finite and at most 100 mm, above 0 (a clearance may be 0), and `name` must not be
  empty or hold control characters; before, any value was written. A call that names
  no value on a class both copies have sends nothing (`kicad_copy: unchanged`).
- **`get_netclasses`: new `kicad_unsaved`** (and `sources.kicad_unsaved`): the
  netclass settings the KiCad holding the board has in memory and its file does not
  (`netclass`, `field`, `kicad_mm`, `project_file_mm`; `field: priority` with
  `kicad` and `project_file`; or `only_in`). `null` when no KiCad holding the board
  listed its classes. When it is not empty, a `warning` says that KiCad's next save
  writes its copy over the file, and how to keep either copy.
- **`assign_net_to_class` still refuses while KiCad holds the board** (KiCad 10's
  IPC API has no netclass-pattern command); the refusal now names the steps in
  KiCad's Board Setup.
- **`create_custom_drc_rule` takes several rules at once.** New `rules` (1 to 64
  items, each `{name, rule}` or `{name, constraint, minimum_mm}`) instead of
  `name`/`rule`/`constraint`/`minimum_mm`, and `replace_existing` (with `rules`
  only; replaces a rule of the same name in place). One preview, one
  `plan_revision`, one apply; nothing is written unless every rule is valid. `name`
  is no longer required at the top level (the schema's `oneOf` asks for it in the
  single forms). New result fields: `rules` (`name`, `action`: `created`,
  `replaced`, `edited`, `deleted`, `unchanged`) and `board_source`; the single forms
  keep `rule`.
- **The three custom-rule tools work while KiCad holds the board or the schematic**
  (they refused before). KiCad never writes `.kicad_dru` when it saves and reads it
  again at every DRC. The target DRC runs on the board KiCad holds when it answers
  over IPC (`target_board_drc.source: scratch_copy_of_live_board`), else on the
  saved file. With a live board the plan revision binds the rules file and the
  project, not the board's text. New `kicad` note on a live board, `warning` when a
  board lock exists but KiCad did not answer.
- **`route_specctra_dsn` (fastroute): one rules step.** With length groups or pairs
  with `max_skew_mm`, `completion.next_steps` gives one `create_custom_drc_rule`
  call with every rule in `rules=[...]` (JSON; split into calls of at most 64 rules),
  followed by a line for each rule that needs a note; before, one line per rule.

## Unreleased: `plan_convergent_placement` runs in the background

**A behaviour change.** A call with `board` no longer waits for the plan. It answers
at once with `status: started`, a `run_id`, `board`, `effort`, `planned_from`,
`records` (the run folder) and `next_steps`. Before, a run at effort h could outlast
the MCP client's time limit (the client gives up after about 1,800 s), and its
result was lost.

- **New arguments:** `run_id` (report a run) and `wait_s` (with `run_id` only: wait
  up to 0 to 600 s for the run to end; default 0). `board` is no longer required: a
  call gives either `board` (with `effort` and `fastroute_path`) or `run_id` (with
  `wait_s`), and any mix is refused.
- **A running run** answers `status: running` with `run_id`, `board`, `elapsed_s`,
  `phase` (`starting`, `generating`, `converging`, `routing`, `writing`),
  `candidates` (`generated` of `generate_total`, `converge_runs`, `to_route`,
  `judged`, `routed`), `effort_level_reached` (family C's effort level),
  `routing_effort`, `records` and `next_steps`. A run of another Konnect process adds
  `served_by_pid` and `progress_as_of`; its progress is the last one it wrote (every
  10 s). `converge_runs` also counts the starts a stop rule discarded, so it can end
  above the result's `search.converge_runs`.
- **A finished run** answers the whole result as before (`status` `planned`,
  `planned_with_gate_failures`, `no_candidate` or `not_routed`, `apply_with`,
  `winner.moves`, `winner.change`, ...) plus `run_id`. It is kept in the run folder
  (`result.json`, beside `run.json`, the run's record), so the same call reads it
  after a server restart, as long as the folder exists.
- **Errors:** a failed run is an error result with `status: failed`, `error`,
  `run_id`, `board`, `records` and `next_steps`; a run whose server stopped before it
  ended is the same with `status: interrupted`. A second start on a board with a run
  is refused, before KiCad is read, and names the running `run_id`. An unknown or
  malformed `run_id` is an argument error. A report call needs neither KiCad nor the
  board open.
- **No synchronous mode** and no cancel call: no caller needs either. A board's run
  ends by its own stop rules. A server that ends (its stdio closed or failed, or a
  reload) stops its runs first and starts no new one, so their router processes are
  killed rather than left running; such a run reads `status: failed` with `error`
  saying the server stopped. A signal that kills the server (SIGTERM, SIGKILL) skips
  that, as before this change: Konnect installs no signal handler, and an HTTP-only
  server ends only so. Its run then reads `status: interrupted`.
- **Migration:** after a start, call again with `{"run_id": ..., "wait_s": 300}`
  until `status` is not `running`, then read the result as before.

## Unreleased: the route and placement results say what they did not check

Additive only: no argument changes, nothing removed or renamed, `status` unchanged.

- **`route_specctra_dsn` (fastroute): new top-level `summary`**, in the result with a
  winner and in the one without.
  - `summary.lengths`: `checked` (the judge checked lengths: the design intent
    declares a group or a pair skew, or the board's `.kicad_dru` has a length or skew
    rule) and `line`. When nothing was checked, `likely_pairs` (`positive`,
    `negative`, `pattern`) lists the board's nets whose names read as pairs (`+/-`,
    `_P/_N`, `_DP/_DM`, `_H/_L` and `H/L` on a CAN name, `_A/_B` on a name with
    485), leaving out rails, grounds, terminal pairs (`BAT+`, `VREF-`, `LED+`) and the
    intent's own pairs (by name, by `/name` on a sub-sheet, and by DSN name), with
    `next_step`. Suggestions only: nothing is recorded. The line names an intent or a
    rules file that could not be read.
  - `summary.pours`: `tried` (the DSN has a plane, so both shapes ran),
    `omitted_at_export` (the manifest's `pours_omitted` on a board with a pour), `shapes` (`shape`,
    `launched`, `judged`, `all_gates_pass` per shape), `winner_shape` (only a judged
    winner) and `line`.
  - `completion.not_checked` is `["lengths"]` when lengths were not checked. The
    result without a group still has no `length_matching` (Row LT, L15).
- **`plan_convergent_placement`: the winner says what moves.** New
  `winner.moves` (`reference`, `dx_mm`, `dy_mm`, `distance_mm`, `rotation_deg`, at
  most 8, largest move first; only parts that move or turn), `winner.moves_total`,
  `winner.largest_move_mm` and `winner.change` (`none`, `small`: every move at most
  0.5 mm and nothing turned, or `placement`). `winner.moved_parts` keeps its meaning
  (the placements in `apply_with`). With `none` or `small`, the first of `notes` and of
  `next_steps` says that no meaningful placement change was found.

## Unreleased: `routing.rank_key` defaults to `pours` (folded into Row ZR, stage ZR6)

**A default change.** With no `routing.rank_key` in the user config (absent, or JSON
`null`), `route_specctra_dsn` (fastroute) now ranks its runs by the pour key
(`pour_key`), not by today's key (`key`). `search.rank.ranked_by` says `pours` and
`source` says `default`. No argument changes.

- **To keep today's ranking**, set `routing.rank_key` to `"routing"`
  (`save_user_config(key_path='routing.rank_key', value='routing')`).
- `"pours"` set explicitly ranks as before; both keys are still written for every judged
  run, and `search.rank.other_winner` names the run today's key would have chosen.
- The placement tools' routing calls (`plan_convergent_placement`) still rank by today's
  key and do not read the setting.
- What follows from the key that ranks is unchanged in kind: the winner, the judged runs
  that keep their files, the tuned candidate a run keeps, and the key the ground-via
  prune compares.

## Unreleased: a ground via at every reference change (Row ZR, stage ZR6)

`route_specctra_dsn` (fastroute) adds a ground via beside each signal via that changes
reference plane with no ground via within `stitch_via_max_mm` (checklist 3.2), on every
judged run before the rank, and writes the winner's into the delivered session. Design:
"ZR6" in `docs/ZONE_ROUTING_DESIGN.md`. No argument changes; nothing is removed or
renamed. The placement tools' routing calls (`plan_convergent_placement`) run without it.

- **A judged run's board can hold vias its session does not.** The judge runs one
  reference round after the stitching rounds; it keeps the stitched board only when
  KiCad's unconnected count is equal, no KiCad rule's count is higher, every gate says
  the same, no entry of either key (`key`, `pour_key`) is higher, 3.2's count is lower,
  no other net's fill shrinks, and 3.1, 3.3 and 4.1 are not worse. `key` and `pour_key`
  are then the stitched board's.
- **New field in each judged run's `run.json`: `judged.reference_stitch`**, when the
  round ran (the switch is on and the audit counted an unstitched change): `outcome`
  (`kept`, `refused`, `none_needed`, `no_proposal`, `planner_refused`, `failed`),
  `reason`, `targets`, `skipped` (`subject`, `reason`), `proposals`, `written_vias`,
  `dropped`, `vias` (the kept vias: `net`, `x_mm`, `y_mm`, `size_mm`, `drill_mm`),
  `before` and `after` (each board as the guard read it: `unconnected`, `violations`,
  `gates_passed`, `key_routing`, `key_pours`, `fill_mm2`, `checklist`, `scored`),
  `retried` (`dropped_vias`, `because`), `refused_by`, `remaining` (`subject`, `net`,
  `reason`), `kicad_runs`, `seconds`.
- **New measures, in every judged run (`measures`, `search.winner.measures`):**
  `reference_vias` (the vias the round added that the run's session does not hold; 0
  for a delivered winner) and `checklist` (`length_off_reference_mm`,
  `unstitched_layer_changes`, `floating_ground_mm2`, `floating_ground_islands`,
  `worst_loop_mm`: items 3.1, 3.2, 3.3 and 4.1 of the judged board's audit). No gate and
  no key reads them. A `run.json` recorded before this change has neither; a reader takes
  0 and nulls.
- **New field `search.reference_stitch`** (also in `search.json`): what the delivery of
  the winner's vias did, after the ground-via prune: `outcome` (`delivered`,
  `nothing_to_deliver`, `rejected`, `no_padstack`, `failed`), `reason`, `vias`,
  `refused_by`, `seconds`. With `delivered` the written session (`stitched.ses` in the
  winner's run folder) holds the vias, and the winner's judge is that session's.
- **`completion.judged.reference_vias`**: the winner's vias the session lacks. When it is
  above 0, `status` stays the router's as it does for `stitching_vias`, the reason says
  why, and `completion.next_steps` ends with `plan_route_refinement` (`stitching`, the
  vias' nets), `route_batch` and `run_drc`.
- **`plan_route_refinement` is unchanged** (the strict profile). The judge's round calls
  the planner in-process with a profile that accepts local pad and footprint
  `zone_connect`, `thermal_*` and `clearance` overrides (the clearance kept per item) and
  teardrop zones with no UUID (as copper of no net).
## Unreleased: `plan_pours`, the design intent's `pours`, `add_zone`'s settings (Row ZR, stage ZR4)

Design: `docs/POUR_PLAN_DESIGN.md`.

- **New tool `plan_pours(board, board_source?)`** in the `pcb_board` toolset. It is
  read-only. It divides the copper layers among the board's ground and power nets by
  rule, has KiCad refill and check that plan on a scratch copy, and returns each zone as
  the exact arguments of `add_zone`. Result: `status` (`planned`,
  `planned_with_findings` or `nothing_to_propose`), `stack`, `nets`, `proposals`,
  `not_proposed`, `rule_areas_filled`, `check`, `next_steps`, `sources`,
  `source_evidence`. It writes only below Konnect's state folder
  (`pour-plans/<stamp>-<sha8>/`). `check.clean` also needs every pad the pours should
  reach to be reached (`check.unreached`, by net). When KiCad's first fill starves a
  thermal pad or leaves one unreached, the plan is filled once more with smaller thermal
  values (gap 0.3 mm, spoke the larger of 0.4 mm and the minimum width) and the better
  fill is kept; `check.thermal_steps`
  lists each fill, and the proposals carry the kept fill's values.
- **`add_zone` and `add_copper_pour` gain four arguments:** `thermal_gap` (mm, default
  0.5), `thermal_bridge_width` (mm, default the larger of 0.5 and `min_width`),
  `island_removal` (`always` by default, `never` or `below_area`) and `island_min_area`
  (mm², above 0 and at most 2000; only with `below_area`, and required there). Both the
  IPC path and the file path write them, and the result echoes all four. A call with
  none of them writes the zone it wrote before, byte for byte apart from the UUID.
- **What changes for an old call:**
  - a call that only raises `min_width` above 0.5 now gets a spoke width of that size;
    before, it got 0.5, below the minimum width, so KiCad made no spoke at all;
  - a clearance or thermal gap below 0, a minimum width of 0 or less, a thermal bridge
    below the minimum width, an unknown `island_removal`, and a value of the wrong type
    (a string where a number is wanted, a priority that is not a whole number) are now
    refused, where they used to fall back to the default. A refused call reaches
    neither KiCad nor the file;
  - a net name or a layer that holds `"` or `\` is written escaped. It used to be
    written raw, which broke the board's text. Every other name is written as before.
- **The design-intent record gains a section `pours`**:
  `[{net, layers?: [copper layers], notes?}]`. Set it with
  `set_design_intent(section: "pours")`. Each entry is an explicit request and wins over
  `plan_pours`'s rule. A record without `pours` is written exactly as before, and
  `schema_version` stays 1. **A Konnect older than this one refuses the whole record
  once it has `pours`**, for every tool that reads it, because the record is closed. So
  install the 1 Kopper package with this stage before `pours` is written into a
  project. `missing_sections` never lists `pours`.

## Unreleased: the ground track before the lengths, and the plane loss in 2.5 % steps, in the pour key (Row ZR, stage ZR5, PK19 and PK20)

The layout of `pour_key` and one of its steps change; `key` and the default
`routing.rank_key` (`routing`) do not. Design: PK19 and PK20 in
`docs/POUR_RANK_DESIGN.md`. No argument changes.

- **The plane-loss step (entry 8) is 2.5 %** of the planes' area (was 5 %), rounded half
  away from zero as before.

- **The pour-track step is entry 9** (was 14), right after the plane-loss step and
  before the signal length step, and it steps in 5 % of the pool's shortest signal
  length (was 2 %).
- **Today's entries 7 to 10 move to 10 to 13** (were 9 to 12); the area-loss step is
  entry 14 (was 13). Pour faults (7), the plane-loss step (8), and entries 0 to 6, 15
  and 16 stay.
- **A reader of `pour_key` by index** follows: under `pours` the ground-via prune's
  refusal for a longer signal step is `key:10` (was `key:9`), and a longer pour track is
  `key:9` (was `key:14`). A `pour_key` recorded before this change uses the old layout.

## Unreleased: the pour key and `routing.rank_key` (Row ZR, stage ZR5, part 2)

`route_specctra_dsn` (fastroute) computes a second rank key for every judged run, and a
user-config setting says which key ranks. Design: `docs/POUR_RANK_DESIGN.md`, part 2. No
argument changes; nothing is removed or renamed.

- **New user-config key `routing.rank_key`**: `"routing"` (today's key, the default
  then) or `"pours"` (the pour key). There is no tool argument. With it absent or
  `routing`, every ranking was today's, exactly. Since ZR6's PR the default is `pours`
  (the entry above).
- **The user config is read on every fastroute call.** Before, a call that passed both
  `effort` and `fastroute_path` did not read it. Now a config file that does not parse,
  a `routing` that is not an object, or a `routing.rank_key` that is not one of the two
  names refuses the call (`invalid_configuration`, naming the file), before anything
  is made. A bad value of another key still refuses only the calls that read that key.
  The routing calls of `plan_convergent_placement` rank by today's key and do not read
  the setting.
- **New fields.** `pour_key` (17 whole numbers) beside `key` in every judged run's
  `run.json`, in `search.winner`, and in `search.pour_prune.before`. `search.rank` in
  the result and in `search.json`: `ranked_by` (`routing` or `pours`), `source`
  (`user_config`, `default` or `fixed`), `other_key`, `other_winner` (the index of the
  run the other key puts first among this call's judged runs, `null` when none was
  judged) and `same_winner`.
- **What `pours` changes:** which run wins, which judged runs keep their files, which
  tuned candidate a run keeps, and the key the ground-via prune compares. The engine's
  input does not change.

## Unreleased: the pour record (Row ZR, stage ZR5, part 1)

`route_specctra_dsn` (fastroute) records what the routing did to the board's pours,
against KiCad's own fill of the board before it was routed. Design: "Pour damage
(part 1)" in `docs/POUR_RANK_DESIGN.md`. No argument changes. Nothing is removed or
renamed, and no gate, rank or routing changes.

- **New field `search.baseline.pour_fills`**, also in `search.json`, when the call has
  pour nets: one row per pour net and copper layer of the unrouted board after KiCad's
  refill (`net`, `layer`, `pieces`, `largest_mm2`, `area_mm2`, `islands`). A piece KiCad
  saved as an island (`(island yes)`) is not counted in `pieces`, `largest_mm2` or
  `area_mm2`, only in `islands`. When the rows cannot be read, `pour_fills` is absent
  and `pour_fills_error` says why; the baseline still stands.
- **New field `measures.pours.damage`** in every judged run's `run.json` and in
  `search.winner.measures`, when the baseline has its rows: `lost_fills` (pour net
  layers that had fill before routing and have none after), `plane_loss` (the share of
  the pour nets' planes, each net's largest piece on its best layer, that is no longer
  kept, weighted by area), `area_loss` (the share of pour copper that is gone), `nets`
  (one row per pour net: `plane_layer`, `plane_mm2`, `kept_layer`, `kept_mm2`,
  `kept_share`) and `layers` (the "after" rows, in the baseline's order). Both shares
  are from 0 to 1, and 0 means undamaged.
- **Absent when there is nothing to compare:** a call with no pour net has neither
  field; a run judged against a baseline without rows has no `damage`. A record written
  before this change still reads: `damage` is optional.
- A call with no pour net writes exactly what it wrote before.

## Unreleased: the winner's redundant ground tracks are removed too (Row ZR, stage ZR0c)

`route_specctra_dsn` (fastroute): after ZR0b's via sweeps, the prune also tries the winner's
other ground-pour wires, a whole chain at a time (wires joined end to end through points where
exactly two of the net's wires meet and no via stands). A chain goes under ZR0b's own test (P5).
Then, when a chain went, one more via sweep. Design: stage ZR0c in `docs/ZONE_ROUTING_DESIGN.md`.
No argument changes.

- **The delivered session can hold fewer ground wires than ZR0b left.**
- **`search.pour_prune` gains `chains_before`, `chains_tried`, `chains_removed` and
  `chains_kept`** (clause to count, like `vias_kept_with`). `wires_removed` and
  `track_mm_removed` count every removed wire, chains included.
- A winner with ground wires and no ground via is no longer `skipped`: the skip reason is now
  "no via and no wire chain on a ground pour net".

## Unreleased: the winner's redundant ground vias are removed (Row ZR, stage ZR0b)

`route_specctra_dsn` (fastroute) removes, from the winning session only, the vias of
ground pours that the filled pours make redundant, each with the wires that end at it.
Design: stage ZR0b in `docs/ZONE_ROUTING_DESIGN.md`. No argument changes.

- **The delivered session can hold fewer ground vias and wires than the router
  wrote.** A via goes only when KiCad's refill and DRC on a copy of the board find no
  more unconnected items and no more violations of any rule, no pour loses fill, and
  the judge's rank key and the layout audit's stitching, decoupling-loop and scored
  checks are no worse. The pruned session is then judged in full again and replaces
  the winner only when it passes every gate with no stitching via and its rank key is
  no higher; otherwise the router's session is delivered as before. Only nets the
  layout audit calls ground are touched (a pour the design intent makes a power rail
  is left alone), and only a winner that passed every gate without stitching.
- **When the pruned session is kept**, `ses_output_path`, `completion.judged`,
  `search.winner` and `artifacts.judged_board` are the pruned session's. It is
  `pruned.ses` in the winner's run folder and its judged board is under
  `judge/run-<index>-pruned`; the router's session and its judged board stay in the
  search folder.
- **New result field `search.pour_prune`**, also in `search.json` and in the winner's
  `run.json`: `outcome` (`pruned`, `nothing_removed`, `rejected`, `skipped` or
  `failed`), `reason` (why, when it was not pruned), `nets` and `nets_left_alone`,
  `vias_before`, `vias_removed`, `wires_removed`, `track_mm_removed` (for `rejected`,
  what the prune would have removed: the delivered session keeps them all),
  `vias_kept_with` and `vias_kept_alone` (for the vias that stayed, how many each
  check refused, tried with their wires and alone), `checks` and `audits` (the KiCad
  runs and layout audits it made), `ended_by`, `seconds`, and, when the pruned session
  is delivered, `before` (the router's session, its rank key and its judged board).
- **The prune's time comes after the search**, outside the effort's time: one or two
  KiCad refills and DRCs a ground via a sweep, most with a layout audit, at most three
  sweeps and 400 checks, then one full judge, all one after another.
  `search.pour_prune.seconds` says how long it took.
- `plan_convergent_placement` and the placement bench do not prune: their candidates'
  routing is unchanged, and their results have no `pour_prune`.
- A reader of an older result, which has no `search.pour_prune`, reads the prune as
  not run.

## Unreleased: the judge's pour measures (Row ZR, stage ZR0)

`route_specctra_dsn` (fastroute) records what each judged run did to the board's
pours. Design: stage ZR0 in `docs/ZONE_ROUTING_DESIGN.md`. Nothing about the
routing, the gates or the rank key changes.

- **New measures field `pours`**, in every judged run's measures
  (`search.winner.measures`, each judged run's `run.json`, and a Tune row's untuned
  measures), when the manifest has pours; absent otherwise:
  - `open_before_stitching` and `open_after_stitching`: KiCad's unconnected items
    on the pour nets after the first refill and on the last board;
  - `pieces`: a count of fill pieces, summed over every pour zone and copper layer
    of the last board (a whole pour on two layers counts 2); zones inside
    footprints are not read;
  - `largest_piece_share`: the lowest share of a zone layer's fill that its largest
    piece holds (`null` when nothing is filled);
  - `unfilled`: pour zone layers with no saved fill;
  - `starved_thermals`: KiCad's `starved_thermal` violations on the last board,
    board-wide (the same count as `violations["starved_thermal"]`; 0 when the project
    ignores the rule);
  - `false_connected` and `false_open`: `null` until the engine models the fill
    (stage ZR1).
- **New measures field `pours_error`**, only when the pours could not be measured:
  the reason. A failed pour measure never fails the judged run or rejects a Tune
  candidate; `pours` is then absent.
- A reader of an older result, which has neither field, reads them as absent.

### Stage ZR1: the engine's fill model beside KiCad's refill

`route_specctra_dsn` (fastroute) tells the engine each pour's fill settings and compares
the engine's prediction with KiCad's refill, pad by pad. Design: stage ZR1 in
`docs/ZONE_ROUTING_DESIGN.md`. The routing, the gates and the rank key do not change.

- **The search folder holds `zones.txt`** when the call's zone plan models at least one
  pour. The Full, Fallback and Polish passes of a variant with planes (as exported) are
  sent `--x.zones=<folder>/zones.txt`, after `--layer-heights=` and before
  `--initial-session=`; the pours-omitted variant and the Tune pass never are. A
  fastroute build that does not know `--x.zones` refuses that pass, so such a call needs
  the engine build that does (the package pin, in its own change).
- **New result field `pours`**: the call's zone plan. `zones`, the pours the engine
  models (`plane_index`, `net`, `layer`, `uuid`, `settings`: `clearance_mm`,
  `min_width_mm`, `connect`, `thermal_gap_mm`, `thermal_bridge_mm`, `priority`,
  `islands`); `legacy`, the pours sent as today or left out, each with its `reason`;
  `pad_lines` and `keepouts` (counts); `min_spokes`, `edge_clearance_mm`,
  `hole_clearance_mm`, `teardrop_mm`; `zones_file` (`null` when nothing is modelled).
  A plan that cannot be made is `{"error": …}` and sends no file. Present on a
  successful result and on the no-winner error.
- **New `run.json` field `engine_planes`** in each judged run's record, beside
  `group_search`: the report's `planes` object of the run's kept routing pass, as
  fastroute wrote it, with `connected_pads` given as `connected_pad_count`. The key
  `planes` (the variant's plane nets) is unchanged.
- **New field `search.winner.engine_planes`**: the same, with the open and starved pad
  lists given as `open_pad_count` and `starved_pad_count` too. Absent when the winner's
  pass reported no `planes` (the pours-omitted variant, or no zones file).
- **`pours.false_connected` and `pours.false_open` are filled** for a judged run whose
  pass reported `planes` with no error: the pads the engine called connected that KiCad's
  first refill (before any stitching round) does not, and the pads the engine left open
  that KiCad connects. KiCad's side is the layout audit's grouping over the saved fills,
  read with the engine's rule: a pad is connected only when its copper group holds more
  than half its net's pads, so a tie leaves every pad of the net open (check 3.3 keeps
  its own main group). `null` for the pours-omitted variant, for a Tune candidate's
  board, when the engine reports an error (its text is then in `pours_error`), and when
  KiCad counts 0 unconnected items on the modelled nets while the grouping finds a pad
  open.
  For a winner whose pruned session was delivered, these two are the comparison of the router's own session, which the engine modelled; the pruned session was never modelled.
- **`pours_error` may now sit beside `pours`**: when the comparison could not be made
  (a pad that cannot be named, a `planes` object that does not read), the ZR0 measures
  stay, both counts are `null`, and `pours_error` gives the reason. A failed comparison
  never fails the judged run.

### Stage ZR2: the model as the routing truth, and the closing stage

`route_specctra_dsn` (fastroute) needs build x21 (`C** + BR1 + W8P + GS + ZR2`). With
`--x.zones` the engine routes the modelled pour nets by its fill model and closes what
is left open before the board is written. Design: "ZR2 as built" in
`docs/ZONE_ROUTING_DESIGN.md`. Konnect's arguments, the gates and the rank key do not
change.

- **The report's `planes` object gains keys**, which `engine_planes` in each judged
  run's `run.json` carries as fastroute wrote them:
  - `closings`: one object per closing, with `name`, `rounds` (`open_before`, `routed`,
    `spoke_tracks`, `open_after`), `left_open` (`item`, `kind`), `left_open_count` and
    `stopped`;
  - `closing_spoke_tracks`, `redraw_total_s`, `redraws_reused`, `redraw_points`,
    `search_cut_ends`.
  `left_open` is the router's view of what is still open, so it can name a pad that
  `connected_pads` holds.
- **In `search.winner.engine_planes`** each closing's `left_open` list is given as its
  `left_open_count` only.
- A reader of an x20 result, which has none of these keys, reads them as absent.

### Stage ZR3: the cut cost, and no move that adds pour damage

`route_specctra_dsn` (fastroute) needs build x22 (`C** + BR1 + W8P + GS + ZR3`). Every
routing pass that sends `--x.zones=` now sends `--x.zones_cut=2,2,4` right after it, and
the probe sends it too, so an x21 build is refused by name. Design: "ZR3 as built" in
`docs/ZONE_ROUTING_DESIGN.md`. No argument changes; the gates and the rank key do not
change.

- **The report's `planes` object gains keys**, which `engine_planes` carries as
  fastroute wrote them: `zones_cut` (the three weights), `zones_cut_applied` and
  `spokes` (`pins`, `reference`, `kept`, `lost`, `pins_losing`: the thermal pins' kept
  spokes against the run's first snapshot).
- **The group search summary** (`group_search` in each judged run's `run.json` and in
  `search.winner`) keeps, when the engine reports the pour state, the `pour` object of
  `start` and `end` (`pieces`, `starved`, `spokes_lost`, `largest_share`) and a new
  `pour_worse` (the moves only the "never more pour damage" rule refused). Without the
  pour state, as for the pours-omitted variant, the summary is as before.
- A reader of an x21 result, which has none of these keys, reads them as absent.

## Unreleased: the smart-router switches with fastroute (Row GS)

`route_specctra_dsn` (fastroute) routes every Full, Fallback and Polish pass with
`--x.oct_bound`, `--x.opt_follow_rips=2` and `--x.group_search`, and with the
manifest's pour nets in `--x.gs_uncounted`. Design: decision D25 in
`docs/ROUTE_SEARCH_DESIGN.md`.

- **The candidate build is x19** (`C** + BR1 + W8P + GS`). A fastroute build without
  the three switches or `--x.gs_uncounted`, x18 included, is refused by the probe
  before anything is routed, with the switch it lacks named; the setup steps say
  where the candidate goes. A 1 Kopper package that bundles x18 must be built again.
  The probe proves that a build knows the switches, not which build it is:
  `engine.sha256` in the result, and the package pin, say that.
- **`plan_convergent_placement` changes too.** It locates fastroute the same way and
  routes its candidates through the same call, so it refuses x18 and its candidates
  are routed with the group search. Its measured parameters and timings (Rows PS, CP
  and CT) were measured on x18 and are not measured again here. The placement bench
  routes through the same call.
- **New result field `search.winner.group_search`**: `ended_by`, `passes`,
  `kept_moves`, `largest_group`, and `start` and `end` with `length_mm`, `vias` and
  `cost_mm`. It is absent when the winner's kept pass reported no group search.
  Each judged run's `run.json` in the search folder holds the same summary.
- **`engine.switches`** lists every fixed switch a routing pass sends: the candidate
  switches, then the three search switches (it listed the candidate switches only).
- The search folder holds `uncounted.txt` when the manifest has pours. Nothing
  else in the arguments changes.
- **The Tune pass and the pair passes change with the engine.** x19 carries the
  engine's row FT (the tuner keeps off its own net, pair nets end clean), so Row LT's
  Tune pass and Row DP's pairs route differently on x19 even though the Tune pass
  gets no search switch. Checked by pipe on the public fixture (Row GS section of `CREATION_HANDOFF.md`): Row LT's case still tunes in one round with nothing dropped and passes G4, and Row DP's pair stays coupled at its 0.3 mm gap.

## Unreleased: matched lengths with fastroute (Row LT)

Nets that must have matched lengths are declared in the design intent, and
`route_specctra_dsn` (fastroute) tunes and checks them. Design:
`docs/LENGTH_TUNING_DESIGN.md`.

- **`set_design_intent`** accepts two more optional fields, still
  `schema_version` 1: `interfaces[].length_groups[]` = `{name, nets[],
  tolerance_mm, target_mm?, notes?}` and
  `interfaces[].differential_pairs[].max_skew_mm`. A record without them is
  written as before. A Konnect build from before this change refuses a record that
  uses them (unknown field), which is correct: it cannot honour them.
- **`route_specctra_dsn`, fastroute.**
  - A length group, or a pair's `max_skew_mm`, that cannot be applied refuses the
    call before anything is routed (`invalid_configuration`, naming the group, the
    net and the fix): a name that matches no net or several, a name with white
    space or one of `# * ? ' " \`, a target no net can meet, an intent that cannot
    be read but declares lengths.
  - A Tune pass runs after the hold sequence when a group exists, with fastroute's
    autorouter stage off (its tail removal would delete held copper), and its row
    is in `passes`. A net whose new meanders touch its own copper is left out and the
    pass runs again (up to 3 passes per candidate). When the DSN has a plane of a net
    outside the tune file, a second, pour-safe candidate
    (`--router.plane_as_obstacle=true`) is tuned too. The judge judges the run's
    untuned session and each candidate, rejects a candidate that is worse than the
    untuned board in unconnected items, in any DRC type except the two length keys,
    in undersized nets or narrow paths, in tracks below their floor, or in the audit's
    routed share or completion (by the numbers), and chooses the best of the untuned
    board and the candidates left by the rank key; an exact tie goes to the untuned
    board. In a call with a group or a pair skew, the judge's scratch projects (the
    baseline's included) set `track_dangling` to at least `warning` and
    `unconnected_items` to at least `error`. The
    session the call writes and `result_pass` are the chosen board's; the pour-safe
    candidate is judged only when the free one is rejected or fails G4. Judge
    folders `judge/run-<i>-untuned` and `judge/run-<i>-pour-safe` are removed with
    the other runs' boards, and a run folder keeps the `fastroute.log` and `tune.ses`
    of each discarded or failed Tune pass (`run.json` names them under `tune`). A Tune pass
    is not discarded for "changed the copper of <net>" when the net lost only a via stub:
    a held piece with both ends inside the copper disc of one of that net's own vias
    (the padstack's smallest copper radius in the call's DSN), which fastroute's
    load-time trace-end bridges leave out of the session it writes back.
  - Judge gate **G4** checks the groups, the pair skews and KiCad's own
    `length` and `skew` rules, on lengths KiCad measures, and (d) that no checked
    net's copper crosses or overlaps itself and that KiCad's DRC names none in a
    `track_dangling` or `unconnected_items` entry (the net's miss is then its window's
    lower bound, or, for a net in no group, its pair's longer length). `completion.judged.gates`
    gains `g4`; a failed G4 gives `status` `complete_with_gate_failures`, and the
    judged `complete` needs all four gates. `search.runs` rows carry `g4_failed` and
    `length_miss_mm` for a run that was checked.
  - The winner's rank `key` has 13 entries (it had 10): G4 failed, the intent miss
    and KiCad's own length violations come after G3.
  - New result field `length_matching` when the intent declares a group or a skew,
    or the board's `.kicad_dru` has a `length` or `skew` rule: `groups`, `pairs`,
    `layer_heights`, `kicad_rules`, `kicad_violations`, `tune_pass` (the chosen
    candidate's row), `untuned_nets`, `tune_candidates` (each candidate the judge saw: `variant`,
    `passes`, `dropped`, `judged`, `g4_failed`, `rejected`, `reason`, `chosen`; both fields
    only when the winner's run had a Tune pass), `pairs_tuned_net_by_net`, and
    `note`. `untuned_nets` lists every tune-file net the written session leaves untuned, each with its reason: every net with "the judge kept the untuned board: ..." when the judge keeps the untuned board, every net with the last pass's reason when no candidate survived its passes, otherwise the chosen candidate's dropped nets. `completion.next_steps` gains the KiCad
    rule of each checked group, for `create_custom_drc_rule` after
    `apply_specctra_ses`; a skew group that holds a pair with `max_skew_mm` gets a
    `length` rule pinned to the winner's longest net (KiCad checks one `skew` rule
    for a net), and the pair keeps its `skew` rule. Nothing is written for the
    caller.
  - A call with a resolved pair also sends `--layer-heights` to every pass.
  - A board without a group or a skew is unchanged, except where its `.kicad_dru`
    holds `length` or `skew` rules: G4 then counts KiCad's own violations of them
    (the unrouted baseline no longer excuses them in G2), so such a board can get
    `complete_with_gate_failures`.
- **`route_specctra_dsn`, `engine: "freerouting"`** routes as before. With a length
  group or a pair skew in the intent, the result carries `length_matching_note`
  (Freerouting does not tune lengths).
- **`export_specctra_dsn`, `apply_specctra_ses`** no longer refuse a board whose
  `.kicad_dru` holds a rule with only `length` or `skew` constraints: the DSN
  carries neither, so the rule is skipped. A rule that mixes one with another
  constraint is projected or refused as before.

## Unreleased: concave custom pads in Specctra exports

Additive; nothing removed or renamed. `export_specctra_dsn` no longer refuses a
custom pad whose copper is one concave region without holes (a manufacturer's
notched or cross-shaped pad). Its pin is the largest convex part of the copper
that cuts along the copper's own edges can leave around the pad's origin (where
the router attaches the pin and a hole is drilled), or around the anchor's
centre when the origin is off the copper, at least 10 µm inside every cut. The
rest of the copper is written as keepouts of the footprint's image on the pad's
copper layers, widened by 5 µm like copper graphics. The result lists such pads
in the new field `concave_custom_pads` (their labels, `REF-number`), and the
manifest counts their keepouts in `copper_graphic_keepout_count`. A plated
concave pad needs its drill inside the pin. A keepout blocks the pad's own net
too, so that net reaches the pad through the pin only; when the rest hems the
pin in, the connection stays open and the route judge's DRC reports it.
fastroute's pour model sees the rest as copper of no net, so near a concave pad
of a pour's own net it keeps the pour back where KiCad connects it; the judge's
refill decides. A concave pad with no convex part 10 µm around that point is
refused, with that reason (it was refused as concave before).

## Unreleased custom pads in Specctra exports

`export_specctra_dsn` accepts a custom copper pad when its anchor and supported
primitives form one convex polygon on KiCad’s grid and remain convex after
conversion to the DSN grid (a concave one since the entry above). Consumers
of the reverse manifest can now see `"shape": "custom"` on a padstack. Its
`size_x_um` and `size_y_um` describe the KiCad anchor. Read the DSN polygon
for the complete copper boundary. Custom pads use the Rust exporter in native
bridge mode `prefer`. Mode `require` reports that the bridge cannot verify the
polygon. The supported primitive and layer combinations are listed under
`export_specctra_dsn` in [the tool directory](../tool-directory.md).

## Unreleased: the switching hot loops read pin types too

`audit_layout_quality` checks 8.1 and 8.2 find a converter's input and ground
pads by name (`VIN`, `PVIN`, `VOUT`, `IN`, `OUT`; `PGND`), then by net. The net
step now prefers a pad that is not typed `input` or `no_connect` (an enable tied
to VIN, a mode input tied to ground), and falls back to any such pad, as before,
when the IC has no other. Loops of converters whose enable or mode pin sits
nearer the switch pad than the real input or ground pin change. One case can
read worse: an input pin a library types `input` and names neither `VIN` nor the
like loses to a farther power pad of another type; a named pin is found by its
name whatever its type.

## Unreleased: the layout audit's decoupling check reads pin types

`audit_layout_quality` check 4.1 (decoupling loop) reads each pad's KiCad pin type
(`pintype`). A pad typed `input`, or any type with `no_connect`, on a power net is
tied to the rail for its logic level (a timer's RESET, an enable or unused input) and
is no longer measured as a supply pin. The loop of a real supply pin now closes at
the IC's nearest ground pad that is not typed that way, when there is one, rather
than at an input tied to ground. A pad with no type, or any other type
(`power_in`, `passive`, `bidirectional`, ...), is measured as before. New metric:
`signal_pins_on_power_nets` (count and the first ten pins). An input left out whose
pin function reads like a supply (`VDD`, `VREF`, `AVCC`, ...) is named in
`needs_human`. Scores and findings of 4.1 change on boards whose ICs have inputs
tied to a rail.

## Unreleased: the route judge accepts the saved form of a live board

`export_specctra_dsn` writes one more manifest field, `source_canonical_sha256`:
the exported board's identity as a tree, without the footprint library metadata
that KiCad's in-memory text carries and its saved file omits. The best-of-N route
judge accepts the saved board when its bytes match `source_sha256` (as before) or
its tree matches `source_canonical_sha256`. Before this, every DSN exported from a
live board was refused with "save the board in KiCad, then export the DSN again",
which saving did not fix. Export the DSN again to get the new field; a manifest
without it keeps the byte check. The route judge also uses the field when it
imports each run's session onto its scratch copy of the saved board. The SES importer
(`apply_specctra_ses`, `plan_specctra_ses_import`) ignores the field and still checks
the live board against `source_sha256`.

## Unreleased: one entry skill, `kopper`

A new bundled skill, `kopper` (`/kopper1:kopper` in Claude's `/` menu), loads the
`konnect` rules and then the workflow skills a task needs. It adds no rules of its
own. Claude has no command that loads a whole plugin, as `@kopper1` does in Codex,
so this is the one entry point there. It is not named `kopper1`: a skill named
like the plugin would share the plugin folder's path, and removing its loose copy
would remove the plugin.

## Unreleased: Claude's skills install as the plugin `kopper1`

`konnect init` (Claude) writes the skills to `~/.claude/skills/kopper1/`
(`.claude-plugin/plugin.json`, `skills/<name>/`) instead of
`~/.claude/skills/<name>/`, and removes the loose copies of Konnect's skill names
that an earlier install left. In Claude's `/` menu they read `kopper1:<name>`.
`init --uninstall` removes the plugin's manifest and skills; a file the owner put
in the plugin folder stays. Codex: when the owner's Codex plugin `kopper1` exists
(`~/.agents/plugins/kopper1/plugin.json`) and Codex has it enabled in
`~/.codex/config.toml`, the skills go into it and into its installed copies
under `~/.codex/plugins/cache/<marketplace>/kopper1/`, and loose copies in
`~/.agents/skills` are removed; otherwise Codex is unchanged. Every
bundled skill's `description` is now one quoted line.

## Unreleased: best-of-N routing with fastroute is the default

Row "best-of-N" (`docs/CREATION_HANDOFF.md`, design `docs/ROUTE_SEARCH_DESIGN.md`).
The owner's decision (2026-11-16): best-of-N routing with the fastroute
candidate is the default of `route_specctra_dsn`, set by an effort level.

- **`route_specctra_dsn`, default engine.** New `engine`: `"fastroute"` (the
  default) or `"freerouting"`. A call with no `engine` now runs a timed
  best-of-N search with fastroute instead of one Freerouting job. To keep
  today's behaviour, pass `engine: "freerouting"`; that engine is unchanged.
- **New `effort`** (fastroute only): `"fast"` (2 runs at once), `"m"` (240 s),
  `"h"` (720 s), `"xh"` (2400 s) per board; under a budget, runs launch until
  the budget, with no run cap. Absent, the user config key
  `routing.effort` decides, else `"m"`.
- **New `fastroute_path`** (fastroute only). Absent, `KONNECT_FASTROUTE`, then
  the user config key `routing.fastroute_path`, then, when the `konnect`
  executable is inside a 1 Kopper package (`1-kopper.json` one folder up), the
  package's own `bin/fastroute`, then
  `~/.local/share/fastroute/candidate/fastroute`. The binary must be the
  candidate build (a probe checks every candidate switch); nothing is
  downloaded or built. With none, the call is refused with `setup`, never
  routed with Freerouting instead. macOS only for now.
- **Arguments per engine.** With fastroute, `jar_path`, `java_path`,
  `max_passes`, `optimizer_enabled`, `job_timeout_seconds`,
  `overall_timeout_seconds`, `allow_neckdown: true` and `width_policy: "retry"`
  are refused by name (`width_policy: "hold"` and `width_fallback` are read:
  every fastroute run holds). With Freerouting, `effort` and `fastroute_path`
  are refused. The schema no longer gives `width_policy` a default; the
  Freerouting engine still runs `"retry"` when it is absent.
- **Result (fastroute).** Today's fields for the winning run (`status`,
  `completion`, `intent_widths`, `width_exceptions`, `passes`,
  `result_pass`), plus `engine`, `effort`, `search` (the count of each outcome, the 20
  best judged runs and the first 20 that were not, the winner, its gates and
  measures, the budget overrun; `search.json` in the search folder lists every
  run) and `completion.judged`.
  `status` is `complete` only when the winner passes all three gates of the
  judge; otherwise `incomplete` (connections open after refill and stitching)
  or the new `complete_with_gate_failures` (DRC or width gate failed). When
  every gate passes and the judge added no stitching via
  (`completion.judged.stitching_vias`, new), `status` is the judge's, not the
  router's count:
  `complete`, or `complete_with_width_exceptions` or `unverified` from the
  winner's width report. A winner whose pour makes a connection fastroute
  counts as unrouted is then `complete`, not `incomplete`, and a winner given
  a plane is no longer `unverified` for that alone. The router's count stays
  in `completion.router_unrouted`. The
  run files stay in `<ses_output_path>.search` (the winner's whole, the others
  as their records).
- **Preflight refusals (fastroute)**, before anything routes: no manifest
  beside the DSN; the saved board is not the revision the export read (save,
  export again); no kicad-cli; an existing `<ses_output_path>.search` folder.

## Unreleased: board quirks KiCad accepts

Row E1 (`docs/CREATION_HANDOFF.md`). Three refusals of boards that KiCad itself
opens, checks and fills, and teardrops written as pours. No argument is removed
and no default changes. A board whose outline ends are all more than 0.01 mm
apart, with unique References and no teardrops, gives the same DSN as before.

- **`export_specctra_dsn`, outline ends.** Edge.Cuts ends within 0.01 mm of
  each other are one corner, as KiCad chains them (KiCad 10.0.1
  `pcbnew/board.h:88`, `DEFAULT_CHAINING_EPSILON_MM`). Before, two ends a
  fraction of a micrometre apart that rounded to different DSN points were
  refused as "vertex ... has degree 1". An end joins the nearest corner, as in
  KiCad. The distance is measured between ends already rounded to the DSN's
  1 um grid, so the limit holds to within 1 um; a wider gap is still refused.
  A line shorter than 0.01 mm is dropped, and an arc whose ends lie within
  0.01 mm is refused as one that starts and ends at one point.
- **`export_specctra_dsn`, teardrops.** A teardrop zone (`(attr (teardrop
  ...))`) is left out of the DSN: it is neither a plane of its net nor a
  keepout, and the importer's pour inventory does not count it. KiCad makes
  teardrops where tracks meet pads and vias and rebuilds them from the tracks
  when it refills, so they belong to the routing. Before, each was a plane of
  its net, so the router took the pads under every teardrop as connected, and
  the nets with one kept their class width instead of their intent width.
  KiCad's native exporter writes them as planes too, so on a board with
  teardrops `prefer` uses the Rust exporter and `require` is refused. The
  response's new `teardrops_skipped` counts them. On a board with teardrops:
  a `pours` zone rule that only a teardrop matched now picks no pour and is
  refused, and a manifest exported by an earlier build no longer matches the
  board's pour count, so export again before importing. Only the attribute
  KiCad 7 and later write is recognised; a teardrop drawn as a plain zone
  (KiCad's old teardrop plugin) is still a pour.
- **`audit_layout_quality`, teardrops.** A teardrop's fill no longer counts as
  a pour carrying its net, so a net whose only zone copper is teardrops gets
  its detour ratio and via-per-connection judging (5.1) like any routed net.
  The fill still counts as copper for connectivity, but it is never the plane
  under a track (reference continuity), and an unfilled teardrop is not an
  unfilled pour.
- **`set_design_intent`, net names.** A net in `currents`, a rail's `nets` or
  an interface's `nets` may begin or end with spaces: KiCad keeps them, so
  `'+5V '` is a different net from `'+5V'`. The name is stored as written. An
  empty or all-space net is refused. Names that are not nets (a rail's or an
  interface's `name`, `kind`, `source_ref`, `fab_target.house`) still refuse
  outer spaces.
- **`export_specctra_dsn`, shared References.** The refusal now names every
  shared Reference with its count and says how to fix it. New argument
  `allow_duplicate_references` (default `false`): when `true`, each later
  footprint that repeats a Reference is written as `<reference>_DUP<n>`, so
  its pads keep pin names of their own, and the new response field
  `renamed_references` lists `reference`, `dsn_name` and `uuid` for each.
  The first footprint in board order keeps the Reference. The router, its
  messages and the manifest's component names use the DSN name; the
  manifest's footprint UUID, and `renamed_references`, lead back to the
  footprint. The native bridge cannot rename, so `prefer` uses the Rust
  exporter and `require` is refused.

## Unreleased: width-first routing

Creation row S9 (`docs/CREATION_HANDOFF.md`). Additive: no default changes,
and a call that passes no new argument routes exactly as before.

- **`route_specctra_dsn` reports track below intent width.** Always on.
  - `intent_widths`: one row per net the export recorded a width for (the
    manifest's `intent_widths`, status `widened` or `already_wide_enough`):
    `net`, `intent_width_mm`, `basis`, `routed_mm`, `below_intent_mm`,
    `below_intent_share`, `longest_below_intent_mm`, `narrowest_width_mm`,
    `stretches_below_intent`, `unmeasured_wires`. A net that owns a pour and
    kept its class width is not judged.
  - `width_exceptions`: each stretch of track below its net's intent width:
    `net`, `intent_width_mm`, `width_mm` (the narrowest in the stretch),
    `length_mm`, `layers`, `ends_mm` (board coordinates). Longest first, at
    most 100; `width_exceptions_total` is the count of all of them.
  - What is measured: a wire given as a `path`, a `polyline_path` or a
    `qarc`, with keywords in any letter case and the session in `um`, `mm`,
    `mil` or `inch`. A wire up to and including half a micrometre below the
    intent width is at width (the importer's own allowance); anything
    narrower is listed.
  - What a stretch is: narrow wires that share an end point, on any layer
    (no via is looked for). A narrow wire that ends in the middle of another
    one (a T) is a stretch of its own, so `longest_below_intent_mm` can be
    shorter than the narrow copper that hangs together there. Copper the
    board already held locked is not in a session and is not judged.
  - `width_unmeasured` and `width_unmeasured_total`, present only when there
    is one: each wire of such a net that could not be measured (an area
    shape, a wire with no shape, a polyline whose lines do not meet): `net`,
    `form`, `reason`, and `width_mm` when the wire states one. At most 100
    rows. `status` is then never a "complete" one, because what is below
    intent width is not fully known: it is `unverified`, or `incomplete`
    when connections are open, or `stopped` when the time ran out.
  - Both are read from the session's own geometry. With no manifest, or one
    that names no such net, the session is not read and the three fields are
    empty (`[]`, `[]`, `0`); nothing else in the result changes.
  - If such a net exists and the session cannot be read for widths, the
    routing stands, `width_report_error` says why, and `status` is
    `unverified`.
- **Two new `status` values.** `complete_with_width_exceptions`: Freerouting
  left nothing, was given no pour as a plane, and `width_exceptions` is not
  empty. `stopped`: under `width_policy: "hold"`, the call's time ran out
  before a later pass could start or while it ran; the session is the one an
  earlier pass finished, `completion.reason` names the pass and its row in
  `passes` says which of the two. The existing values keep their meaning.
  With a plane the status is still never a "complete" one: it stays
  `unverified`, with the exceptions listed beside it. A caller that tested
  `status == "complete"` now sees `complete_with_width_exceptions` where a
  net with a recorded current was narrowed; before, that was `complete`.
- **New argument `width_policy`**: `"retry"` (default) or `"hold"`.
  - `"retry"` is the single run as before: a connection that fails at its
    width is retried at the nets' common floor width, and Freerouting's
    optimizer may re-lay other connections at that width too.
  - `"hold"` runs up to three Freerouting jobs. Full: every net, the retry
    off (`neck_width_um` 0), the optimizer as `optimizer_enabled` says. Only
    if Full leaves connections open, Fallback: started from Full's session,
    the retry at the floor width, the optimizer off. Only if Fallback
    completes, Polish: started from Fallback's session, the retry off, the
    optimizer on. The retry is never sent with the optimizer on.
  - What `"hold"` guarantees, and what it does not. The Full pass has the
    retry off, so with `allow_neckdown` off (the default) it narrows nothing.
    With `allow_neckdown` on, Freerouting may neck a track down at a pin in
    that pass too, and `width_exceptions` lists such a stretch like any
    other. A Fallback has the retry on over wiring
    Freerouting may move: it can re-lay at the floor width a connection the
    Full pass had laid at width, not only the ones that were open. Nothing
    checks which connections a Fallback narrowed; `width_exceptions`, read
    from the final session, is the authority on what ended narrow.
  - A later pass starts from a scratch copy of the DSN that holds the
    earlier session as ordinary wiring (never fixed). Its session becomes the
    result only if its log shows it started with exactly the unrouted count
    the pass before ended with, it holds every seeded net and no typed item,
    and it ended as it must: the Fallback with fewer open connections than it
    started with (one that closes nothing is discarded, since all it could
    have done is narrow track), the Polish with none. Otherwise the earlier
    session stays the result and the pass's row says why (`discarded`,
    `failed` or `stopped`).
  - With no net with a recorded width in the manifest there is nothing to
    hold: the single run is made and `width_policy.applied` is `"retry"`.
- **New argument `width_fallback`**: `"floor"` (default) or `"none"`. With
  `"hold"`, `"none"` skips the Fallback and leaves the open connections open
  (`incomplete`). The Fallback is also skipped when the nets' floors differ,
  as the single run's retry is (`rules_applied.retry_off_reason`). Without
  `"hold"` the argument is not used, and the result says so
  (`width_policy.fallback` is `"unused"`).
- **New result fields.** `width_policy` (`requested`, `applied`,
  `fallback`, and a `reason` when not applied) is in the result when
  `"hold"` was asked for, and also when `width_fallback` was given without
  it (`applied` is then `"retry"` and `fallback` is `"unused"`). Under
  `"hold"` only: `passes` (per
  pass: `name`, `outcome` of `kept`, `discarded`, `failed`, `stopped` or
  `skipped`, a `reason`, `retry_width_um`, `optimizer_enabled`, `seeded`
  counts, `unrouted_at_start`, `router_unrouted`, `effective_settings`,
  `optimizer`, `elapsed_seconds`, `job_id`, `artifacts`, which names only
  files that exist: a pass that never started wrote none); `result_pass`;
  `artifacts.passes_folder`. The top-level `effective_settings`, `optimizer`,
  `job_id` and `completion.router_unrouted` are those of the pass whose
  session is the result; `elapsed_seconds` is the whole call.
  `rules_applied.retry_width_um` stays the one floor width (what a Fallback
  retries at); what each pass was sent is in its row.
- **The plane fallback routes with the same width arguments.** The
  `route_specctra_dsn` step of `completion.if_still_open.fallback` repeats
  the `width_policy` and `width_fallback` this call was given.
- **Files.** Under `"hold"` each pass's DSN, session and Freerouting log are
  kept in `<ses_output_path without .ses>.passes/`. The call is refused
  before routing if that folder exists, as it is for an existing output.
  A call that returns an error leaves no such folder, so the same call can
  be made again: what the failed call wrote is moved to
  `<that folder>.failed-N` (the first free N from 1 to 99, beside the
  output; the error names it), and a folder with nothing in it is removed.
  When all 99 names are taken, or the move itself fails, the folder is
  removed with what it holds, and the error says so. A call that does not
  return (the server is killed or crashes) leaves the folder: remove it
  before calling again.
- **`overall_timeout_seconds` covers the whole call**, every pass of it. A
  pass is given only the time that is left.

## Unreleased: corrected acute-corner reading (row S7b)

Behaviour change, by the owner's decision of 2026-11-13. The acid-trap check
behind `audit_manufacturing` (`dfm::check_acid_traps`), the corner scan of
`audit_layout_quality` item 5.3, the route-refinement planner's corner rows and
the routing bench's corner counts read a junction the same way, through one
function (`corner_reading::read_junctions`):

- A track shorter than 10 um belongs to the junction it touches and gives no
  direction. Ends meet when they round to the same micrometre (a junction
  key); keys joined by such tracks are one junction while the box around them
  has a diagonal of at most 20 um. A longer run of short pieces (a curve or a
  leg drawn in pieces) is real copper and is read piece by piece, every piece
  a leg. Whether a track is shorter than 10 um is decided in whole nanometres,
  so a track of exactly 10 um is a leg wherever it lies. Freerouting leaves
  such tracks while it routes: in a router trial they were all shorter than
  10 um (the longest on a diagonal), and on the seven measured boards each run
  of them stays inside the 20-um bound. Its 45-degree corner smoothing stops 0.1 um short
  of the next corner, and it snaps wire ends to via and pad centres. The audit used to read their direction, so a 135-degree bend with a
  0.1-um track at its vertex counted as a 45-degree acid trap.
- A corner is acute only below 89 degrees, the lower edge of the audit's own
  right-angle band (89 to 91 degrees). A junction at 89.97 degrees used to count
  as acute and is now inside the band.
- A junction inside a pad or via of its net is skipped only when every point
  where its legs end lies inside that copper.

Each caller and what changed for it:

| Caller | Change |
|---|---|
| `audit_manufacturing` | Fewer acid-trap issues on boards with short tracks or near-square junctions. `checks.acid_trap.checked` counts junctions of two or more real legs. New `checks.acid_trap.short_tracks`: tracks shorter than 10 um on the board |
| `audit_layout_quality` 5.3 | `acute_corners`, `right_angle_corners`, `bends` and `acute_found_by_this_scan` read the same junctions; a 90-degree bend carrying a short track now counts as a right angle, and a counted right angle that a short track joins to a third leg no longer does. New metrics `short_tracks` and `junctions_with_short_tracks` |
| `run_design_review` | Its manufacturing part reads the acid-trap check above |
| `audit_layout_quality` 5.3 findings | An acute finding states `minimum_interior_angle_deg: 89`, the rule applied (it said 90) |
| `audit_manufacturing` issue text | The angle is shown in whole degrees rounded down, so a trap at 88.99 degrees reads 88, not 89 |
| `plan_route_refinement` | `before.corners` is the corrected 5.3 count. `t_junction` lists only junctions the corrected check counts: a branch between 89 and 90 degrees from its trunk is no longer a target (before, one 0.17 degrees off square was repaired). Its 0.06-degree guard is unchanged and no longer reached. `chamfer` reads its right-angle rows from the corrected scan, leaving out a right angle that holds a track under 10 um: it reads one key and could only block it. 5.3 still counts such a right angle, and it is neither proposed nor in `blocked`. On PR #63's 11 staged cases the three kinds plan the same repairs as before, and `coverage.blocked_total` is lower, because the corners only the old reading counted make no rows |
| routing bench (`cargo xtask freerouting-bench`) | Its own acute and right-angle counts on the SES use the same function; before, it read every piece's direction, counted each gap of a junction and used 89.5 and 90 +/- 0.5 degrees, so its reports before and after this change are not comparable |

What it does to existing boards (the seven routed boards PR #63 was measured
on; counts only). Acute corners before #63: 11, 5, 5, 5, 5, 5, 5 read as 4, 0,
0, 0, 2, 2, 2; after #63: 8, 5, 5, 5, 3, 3, 3 read as 1, 0, 0, 0, 0, 0, 0. Right
angles after #63: 6, 6, 6, 6, 2, 1, 2 read as 6, 6, 6, 6, 1, 1, 1: one board
gains one from a 90-degree bend with a short track and loses one to a joined
third leg, and two boards each lose one that way; none rises. Short tracks: 15, 14, 14, 15, 13, 12, 13 per board, in 12, 6, 6, 7,
9, 8, 9 junctions; PR #63 made none of them. Each half matters alone: the
short-track rule alone leaves 2, 1, 1, 1, 1, 1, 1 after #63, the 89-degree line
alone 7, 4, 4, 4, 2, 2, 2. No run of short pieces on these boards reaches the
20-um bound, so it changes none of these counts.

## Unreleased: per-zone pours and an honest routing status

Creation row S6, second half (`docs/CREATION_HANDOFF.md`). Additive, plus one
narrowed input.

- **What `pours: "fixed"` writes, stated correctly.** It writes each copper
  pour as a Specctra `plane` of its net, from the zone outline. Freerouting
  2.5.0 reads a plane as a conduction area that does not block other nets: it
  counts the net's pads inside the outline as connected and lets other nets'
  tracks cross it, which cuts the real pour. Earlier text called this "fixed
  copper". The DSN is unchanged. There is no per-zone way to give the router
  a pour that blocks other nets.
- **`export_specctra_dsn.pours`** also takes an object:
  `{"default": "fixed"|"omit", "zones": [{"uuid"?, "name"?, "net"?,
  "layer"?, "policy": "fixed"|"omit"}]}`. `default` is optional (`fixed`).
  A rule picks every pour layer that matches all of its selectors, and
  needs at least one. A zone on two layers is two pour layers, so `layer`
  can split it. Pours no rule picks get `default`. Refused: an unknown key
  or policy; a rule with no selector or no policy; an empty selector; more
  than 256 rules; a `layer` the board has no copper on; a rule that picks
  no pour (one that picks only a rule area names it; rule areas always
  stay); two rules that give one pour layer different policies (both rule
  indexes and the pour are named). Rules that agree are accepted. An object
  with no rules writes the same DSN and manifest as its string. If any pour
  can be left out, `native_bridge_mode: "require"` is refused and
  `"prefer"` uses the Rust exporter, as with `"omit"`.
- **The reverse manifest** adds `pours`: one row per pour layer with
  `uuid`, `name`, `net`, `layer`, `policy` and `chosen_by` (`"default"` or
  `"zones[i]"`). `supported_profile.pours_omitted` keeps its meaning: true
  when no pour reached the router, and the caller asked for that.
  `plan_specctra_ses_import` and `apply_specctra_ses` accept the new rows
  and older manifests without them.
- **Behaviour change, `pours` that is not a string or an object.** Before,
  the handler read any non-string `pours` (`null`, a number, a list) as
  `"fixed"`. Through MCP the declared schema already refused such a value
  at dispatch, so only in-process calls of the handler saw the silent
  `fixed`. Now the handler refuses it too, with `invalid_argument` naming
  the value, `null` included.
- **`route_specctra_dsn`** adds `status` and `completion`. `success` keeps
  its meaning (the job ran and the SES was written).
  - `status`:
    - `complete`: Freerouting's job log reports 0 unrouted and the DSN gave it no conduction area.
    - `incomplete`: the log reports more than 0.
    - `unverified`: the log reports 0 but a conduction area was given, or the count or the DSN's planes could not be read.

    A run with a conduction area is never `complete`. A conduction area is a `(structure (plane …))`, or a `wiring` wire with an area shape (`polygon`, `rect`, `circle`) and a net, which Freerouting reads the same way. Keywords match in any letter case. The last summary in the log decides: if it cannot be read, the count is unknown.
  - `completion`:
    - `router_unrouted`: the last autorouter or optimizer summary in the job log, else `null`.
    - `planes`: net, layer, and the zones that made the plane (from the manifest beside the DSN).
    - `judge` and `complete_when`: complete only when KiCad's DRC on the applied and refilled board reports 0 unconnected items.
    - `reason`: bounded; an error's detail is cut to 160 characters.
    - `next_steps`, each with a `step` number, a `tool`, its `arguments`, and `arguments_from` for values an earlier call returns:
      - Always: `plan_specctra_ses_import`, `apply_specctra_ses` and `run_drc`.
      - With planes, first `save_project` and `create_checkpoint(project)`, which keep the board as it was exported. The import binds the project file by hash, and this save can make KiCad rewrite it; the save step says so, and that a stale revision at the import means exporting and routing again. The `kicad-pcb` skill saves the project before the export, so this save has nothing new to write.
      - With planes, after the DRC: `plan_route_refinement` with `kinds: ["stitching"]` and the plane nets, `route_batch` with the plan's `vias`, and `run_drc` again, repeated for at most 4 rounds.
    - `if_still_open`, with planes: report 1 to 10 open connections as open, the routing not complete. Above 10, fall back.
      - `precondition`: the exporter refuses a board that holds unlocked routing, so the board from the checkpoint comes back first.
      - `fallback`, in order: close the board and the project in KiCad (a manual step); `restore_checkpoint` as a preview, then applied with its revision; `launch_kicad_ui(project)`; open the board in the PCB editor (manual); `export_specctra_dsn` with `pours: "omit"`; `route_specctra_dsn`.

    With no reverse manifest beside the DSN that names an existing board, `next_steps` is empty, there is no `if_still_open`, and `next_steps_missing` says why.
- **`route_specctra_dsn` checks `dsn_path` before anything reads it.** A path that is not an existing regular `.dsn` file is refused with `invalid_argument` on `dsn_path`, before Java is looked for. Before, a missing or wrong path was refused only when routing began. A DSN larger than 64 MiB is now refused too; real exports are well under 1 MiB.

## Unreleased: read-only route-refinement plans

Creation row S7. New `plan_route_refinement` in `pcb_routing` supplies a second
opinion for selective adoption under Q1. It reads the saved board, sibling
project/custom rules and design intent; unsaved editor changes are excluded.
Refill and save before planning. The presence of saved filled polygons does not
establish their freshness. The tool never applies edits, saves, refills or starts
Freerouting, and has no apply argument.

| Argument | Meaning and bounds |
|---|---|
| `board` | Required saved `.kicad_pcb` path |
| `kinds` | Nonempty, unique array of `stitching`, `t_junction`, `chamfer`; omitted means all three |
| `nets` | Optional unique exact net names; omitted or empty means no net filter; unknown names refuse |
| `max_proposals` | Integer 1–200, default 50 |
| `effort` | `quick`, `standard` or `deep`; backend default `standard`; mutually exclusive with `budget` |
| `budget` | Explicit object with all four integer fields: `max_candidates` (1–2,000,000), `max_pair_checks` (1–20,000,000), `max_geometry_work` (1–2,000,000,000), `max_elapsed_ms` (1–120,000); no unknown fields. Each ceiling is the `deep` tier |
| `search_radius_mm` | 0.1–20, default 3.0 |
| `grid_step_mm` | 0.05–1.0, default 0.25 |
| `chamfer_mm` | 0.01–5.0, default 0.5; corner candidates try this setback and three successive halvings |

Unknown arguments refuse. `stitching` seeks through vias contained in the same
net's actual saved fills on at least two layers, near disconnected ground copper
or a same-net reference change. The net filter narrows those candidate nets;
it does not make every named net a ground/reference candidate. A reference
change between different nets is never bridged. `t_junction` reterminates a
supported acute straight-segment T branch perpendicularly; `chamfer` replaces
a supported right-angle pad-exit dogleg with a 45-degree connector. Existing
track widths and attachments are checked before proposing a change; locked
traces and unsupported junctions remain blocked.

Effort changes computational limits, never geometry thresholds or safety checks.

| Tier | `max_candidates` | `max_pair_checks` | `max_geometry_work` | `max_elapsed_ms` |
|---|---|---|---|---|
| `quick` | 20,000 | 200,000 | 20,000,000 | 5,000 |
| `standard` | 200,000 | 2,000,000 | 200,000,000 | 30,000 |
| `deep` | 2,000,000 | 20,000,000 | 2,000,000,000 | 120,000 |

The tiers are one decade apart on the three deterministic counters. A search
ends on the geometry-work limit or the candidate limit, whichever its mix of
cheap and costly positions reaches first; `exhaustion` names it. The pair limit
and the elapsed limit are safety nets. The counters are the same on every run
of one board with one set of arguments; elapsed time is not.

The response reports requested/effective `effort` and its limits, actual counters,
`elapsed_ms` and `exhaustion` reasons. The time limit bounds the search, not the
preparation before it or the mandatory final consistency checks. Preparation
builds the audit model; its netclass pattern matcher takes time proportional to
pattern length times net-name length (it was exponential in the number of `*`
until row A1), so a project file of tens of thousands of multi-wildcard patterns
no longer takes minutes. The cost is still patterns times nets (90,000 patterns:
about 5 s on a 300-net board, about 17 s on a 1,000-net one), the time limit does
not bound it, `preparation_ms` shows it, and `audit_layout_quality` shares it.
A completed checked prefix can survive search exhaustion,
but a candidate interrupted during validation is never returned. Output size,
proposal count and copper-operation bounds remain independent of effort.

Interactive agents establish the effort choice once per board-refinement task,
reuse an existing choice or explicit effort delegation, and ask before increasing
it. This conversation belongs in the shipped PCB workflow. Direct API callers
can use the backend default or supply their choice; no approval flag is required.

The version-1 response identifies `planner: "route_refinement"` and
`mutated: false`. A plan includes `source`, `parameters`, `before.corners`,
`proposals`, `blocked`, `coverage`, `not_checked`, `truncated` and `adoption`.
`source` records SHA-256 fingerprints for the saved board and available project,
rules and intent, and says that live edits and fill freshness are unestablished.
Inputs are rechecked before the plan returns. Proposals carry a stable `id`,
`kind`, exact affected-object `preconditions`, ordinary-tool `operations`,
`checks`, a predicted track-length delta and `depends_on`. The native result
after refill remains unverified. These fingerprints/preconditions describe the
plan's inputs; ordinary editing tools do not consume them as a plan revision.

`coverage` describes the search itself. `phases` lists each requested kind in
search order with a `state` (`complete`, `stopped` or `not_started`) and its own
candidate, pair-check and geometry-work counts. The limits are shared, so every
kind after a stopped one is `not_started` and was never searched.
`candidates_considered` counts the candidates examined, `candidates_rejected`
counts refusals by the guard that refused them, and `proposals_by_kind` counts
the whole checked plan. `effort.used` repeats the counters with
`preparation_ms` and `elapsed_ms`.

`proposals_total` can exceed `proposals_listed`, and `blocked_total` can exceed
`blocked_listed`: a response holds at most 48 KiB and 200 unresolved rows, and a
plan changes at most 200 copper objects. The listed proposals are always an
intact prefix of the checked plan. `exhaustion` names every limit that was
reached: `candidate limit reached`, `proposal response limit reached`,
`copper operation limit reached`, `geometry work budget exhausted`,
`pair-check budget exhausted`, `elapsed search time limit reached`,
`response size limit reached` and `blocked detail limit reached`. When any is
present, adopt what is listed, refill and check, then plan again from the
resulting board. A corner the planner cannot repair appears once in `blocked`
with all its reasons; refused stitching positions are counted in
`candidates_rejected` and not listed one by one.

Proposals are checked cumulatively in their returned order; `depends_on` links
each to its predecessor. A subset needs a fresh comparison and geometry check,
especially when it omits a dependency. `status: "partial"`, `blocked` and
`truncated` preserve unresolved work; read them together with the proposal
counts and coverage. A handler-level refusal returns `status: "blocked"`,
`mutated: false`, no proposals and incomplete coverage. A `planned` status or
empty proposal list is not a routing-completion or DRC verdict. Work and response
budgets can leave candidates unexplored, and the response can omit whole
proposal groups.

The conservative profile requires a saved project, two or four copper layers,
a closed readable outline, known object identities, supported pad geometry,
through vias with one copper size on every layer, and saved fills for copper
zones. Clearance and via dimensions use conservative saved project/class
maxima. A track's width floor is the board/custom minimum or, where wider, the
widest class of its net. The classes of a net are those that name it in
`netclass_assignments` and those whose pattern matches it under KiCad's wildcard
reading: `*` is any run, `?` is any one character, every other character is
literal, the whole name must match and case counts. A class that sets no width
uses Default's, and a net that no class names uses Default. Two limits follow.
KiCad also reads each pattern as an anchored regular expression, and gives a
net that is named like a bus and has no class of its own the class its members
share; neither is evaluated here. Where only one of those puts a net in a wider
class, the planner can list a connector narrower than that class, and
`route_batch` refuses it at adoption ("width is below the live netclass
preferred width") and writes nothing. With several
matching classes the planner uses the widest, which can be wider than KiCad's
priority order gives; it then lists fewer repairs. Only unconditional numeric custom-rule
clearance/width minima are supported. Checks use complete copper envelopes on
all spanned layers, holes, rule areas and the outline, with an additional
0.01 mm margin and 1 nm coordinate rounding. Unsupported rule forms, a local
clearance, zone-connection or thermal override on a pad, a footprint or one
layer of a padstack, any pad or via padstack that gives a layer its own copper
(`front_inner_back`, `custom`, or layer entries with no mode), any item on the
Margin layer, approximate pads,
slotted/offset drills, copper text or footprint copper graphics,
blind/microvias, safety-relevant Beziers and curves outside the bounded
approximation profile refuse. Changed attachments to curved
tracks are blocked unless their original attached segment is preserved. A new
stitching via never lands on a pad of its own net, and its hole keeps the
hole clearance to other-net copper and fills. The copper of an unplated-hole
pad is an obstacle with no net. Every member of a locked group is locked,
through nested groups too. A project that saves `null` class assignments or
patterns has none. Planning takes lock files under Konnect's own state folder
while it reads, and writes nothing else.

One exception to the extra margin (owner decisions, 2026-11-12 and 2026-11-13). A corner repair
shortens saved tracks and adds one connector. The shortened legs are saved
copper and are not certified again. The connector may sit inside the 0.01 mm
margin band only against an exactly modelled obstacle (a straight track, a via,
a rectangular or trapezoid pad, a saved fill), only when it is no closer to that
obstacle than the nearest saved track of the corner it repairs already is, and
never below the nominal clearance.
Curved copper, graphics, keep-outs, round and rounded pads, board edges and
holes always keep the full margin. `checks.saved_clearances_inherited` counts
the obstacles a proposal relied on this for. After every adopted group, run
native DRC and compare it with the DRC before: undo and report a group when a
new entry involves copper it created or changed, or is a clearance, short, hole
or edge entry. Undo and report it too when the count of unconnected items on a
net the group touched rises. A new `unconnected_items` or isolated-copper entry
that names a touched net is a reason to undo only when that net's unconnected
count did not fall: KiCad names the nearest open pair, so the connections that
stay open after a group closes others can appear under new items. Compare the items of an
entry, not only totals: KiCad can name an existing open connection or mask
bridge by a different pair of items from one run to the next, with no change to
the board, so a one-for-one exchange on an untouched net is not a new finding.

What the planner does not achieve. On the boards it was measured on, repeated
plan, adopt, refill and DRC rounds ended after four rounds with nothing more to
propose. Right-angle corners fell to 1–6 per board, but 3–8 acute corners per
board remained by the audit's reading of that time (0–1 under the corrected
reading of row S7b): an acute corner between two tracks, an acute T with no straight
trunk, a branch shorter than the setback and a junction of four track ends are
outside the three proposal kinds. A branch that meets either leg of its trunk
within 0.06 degrees of a right angle is not acute under the corrected reading
(the trunk itself is straight within 0.1 degree), so `t_junction` makes no row
for it and reports nothing; #63's 0.06-degree guard can no longer be reached.
On three of the boards
most ground pads ended in the main ground group, not all: the rest had no
safe stitching position within the search radius. Such findings stay in
`blocked`. The audit's acid-trap check does not examine a track end that lands
mid-segment on another track, so a corner repair is judged there by the
planner's own geometry, not by the audit.
A plan is a set of safe local repairs, not a guarantee of zero acute corners or
of full ground connectivity. This
does not reproduce KiCad's general rule engine or prove fill freshness, thermal
relief, current capacity or connectivity after refill.

Compare the suggestions independently with the AI's own design using
`audit_layout_quality` under identical settings; the planner uses the audit's
defaults and accepts no audit-threshold overrides. Select only justified
groups, re-observe saved sources and affected objects, and replan if their
fingerprints or preimages differ. Use `route_batch` only for creates and
`modify_trace` for the listed in-place changes. Adoption spans ordinary calls
and undo commits, with no atomic full-plan apply or rollback guarantee. Inspect
each call's outcome and readback before continuing; after a partial or uncertain
call, inspect the live board before any retry. After an adopted group, refill,
save, run native DRC and repeat the audit with the same settings. Replan further
work from that resulting state; predicted gains do not replace these measurements.

## Unreleased: suspected zone-fill defect evidence

Creation row S11 adds `zone_fill_check.suspected_fill_defects` to `run_drc`
and `get_drc_violations`. DRC baselines carry the same diagnostic in
`source_evidence.zone_fill.suspected_fill_defects`. No argument, tool, original
DRC count, severity or violation changes.

- `status` is `suspected`, `none_detected` or `incomplete`. A supported
  candidate remains `suspected` when other evidence is incomplete. Inspect
  the separate report coverage; none detected does not establish a clean board.
- `primary_report` identifies saved fills, a CLI in-memory refill or saved IPC
  refill. `comparison_report` describes the existing private-refill pass when
  available. Each gives full `matching_entries`, `distinct_pairs` and
  `unresolved_candidates` counts, or null when inspection was unavailable.
- `newly_reported_after_refill` counts comparison-report entries belonging to
  newly qualifying unordered UUID pairs. It requires stable original board,
  project and rules snapshots, matching copied input, unchanged non-fill
  design inputs, complete candidate inspection, no duplicate UUID and no
  footprint copper zone on either board (rule areas do not count), neither
  report at KiCad's per-rule limit or with a supported rule set to `ignore` in
  the project, no project DRC exclusion of any rule naming either item of any
  newly reported pair, and a changed implicated fill signature. Otherwise it is null with `attribution_reason`. A new rule,
  severity, description, order, position or duplicate for an already qualifying
  pair does not count as a new pair.
- `findings` contains at most ten examples with report phase, rule, UUIDs,
  reported item position, evidence basis and refill attribution. Newly
  reported examples come first. Full counts precede truncation; external
  strings are bounded and truncated identifiers are labelled. Item positions
  are not independently measured overlap points.

The detector recognizes resolved different-net zone/pad and zone/via pairs
under `clearance`, `hole_clearance` (supported plated holes) and
`shorting_items`. Clearance recognition uses the reported actual-zero suffix,
not the required clearance; KiCad's `%.3e` spelling of a tiny nonzero value
reads as nonzero.
The diagnostic reports KiCad's formatted measurement; it does not independently prove physical overlap or an engine bug.
Unknown prose, ambiguous identities, unsupported padstack/removal modes
(including `start_end_only` vias) and unproven snapshots remain incomplete
evidence. A report at KiCad's per-rule limit (499 `clearance`, 199
`hole_clearance` or `shorting_items` entries, excluded markers included; the
limits come from the KiCad 10.0.1 source, not a native run) is `partial`,
and so is a report whose project sets a supported rule to `ignore`, which
KiCad then never tests. A `.kicad_dru` per-rule `(severity ignore)` is not
detected.
Attribution normalization is conservative; unknown format conversions or
topology-only fill changes may remain unproven.

| Field | Values |
|---|---|
| `status` | `suspected`, `none_detected`, `incomplete` |
| `primary_report.provenance` | `saved_fills`, `kicad_cli_refill`, `saved_ipc_refill` |
| `comparison_report.provenance` | `private_copy_refill` |
| report `inspected`, `coverage` | `true`/`false`; `complete`, `partial`, `unavailable` |
| report counts | `matching_entries`, `distinct_pairs`, `unresolved_candidates`: numbers, or `null` when not inspected |
| report `reason` (not inspected) | `not_compared`, `comparison_failed`, `source_changed_or_unavailable`, `board snapshot unavailable`, `project/rule snapshot unavailable`, `board_did_not_parse`, `board_root_unproven`, `ambiguous_net_table` |
| report `unresolved_reasons` (entry counts) | `item_pair_unresolved`, `item_identity_unresolved`, `item_ownership_unsupported`, `actual_distance_unrecognized`, `net_identity_unresolved`, `net_identity_inconsistent`, `copper_layers_unresolved`, `copper_membership_unresolved`, `copper_membership_unsupported`, `pad_copper_unsupported`, `plated_hole_unproven` |
| report `partial_reasons`, `rules_at_kicad_limit`, `rules_ignored_by_project` | `kicad_rule_ignored`, `kicad_rule_limit_reached`, `project_exclusions_unreadable`, `project_rule_severity_unreadable`; rule names; `project_exclusions_unreadable` means the whole `.kicad_pro` could not be read (not valid JSON, or an unreadable exclusion list), so neither its exclusions nor its rule severities were read |
| `newly_reported_after_refill` | a number, or `null` |
| `attribution_reason` | `null`, `not_compared`, `comparison_failed`, `primary_source_unproven`, `comparison_input_unavailable`, `comparison_output_unavailable`, `comparison_input_differs`, `kicad_rule_ignored`, `kicad_rule_limit_reached`, `project_exclusions_unreadable`, `project_rule_severity_unreadable`, `incomplete_report_evidence`, `project_or_rules_changed`, `board_did_not_parse`, `board_root_unproven`, `ambiguous_net_table`, `ambiguous_board_identity`, `footprint_zone_comparison_unsupported`, `zone_owner_unsupported`, `ambiguous_fill_state`, `non_fill_design_changed`, `zone_identity_changed`, `fill_geometry_unresolved`, `implicated_fill_change_unproven`, `drc_exclusion_names_pair` |
| finding `report`, `basis` | `primary`, `comparison`; `reported_zero_clearance`, `reported_short` |
| finding `refill_attribution` | `newly_reported_after_refill`, `already_reported`, `unproven` |
| finding other fields | `rule`, `zone_uuid`, `other_uuid`, `other_kind` (`pad`, `via`), `identifiers_truncated`, `reported_item_position` |
| `findings`, `truncated`, `hint` | at most ten examples; `true` when examples were left out; one of two fixed sentences, chosen by whether any candidate exists |

There are no additional KiCad runs or automatic board/configuration edits.
Caller-requested refills without a before report and `check_zone_fills: false`
can still expose report-only candidates, with null refill attribution. The
engine cause and routing correctness are not established by this diagnostic.
The detector binds board/project/rule files; it does not snapshot the KiCad
version or global configuration.
See [troubleshooting](TROUBLESHOOTING.md#suspected-zone-fill-defect).

## Unreleased: hierarchy-joined circuit review

Creation backlog B4, the #55 follow-up. No new tool or argument. Both
`audit_circuit_design` and its `run_design_review` integration now evaluate one
joined circuit across the reachable hierarchy instead of evaluating isolated
sheet uses.

- Public `scope` changes from `per_schematic_file` to `schematic_hierarchy`.
  `schematic_files` still counts distinct audited files and `sheet_instances`
  still counts audited uses; joining does not turn either count into one.
  Repeated files retain their UUID paths and per-instance reference/unit
  records. Compatible units of a physical component are evaluated together.
- Connections join through supported global labels, global power symbols and
  matching parent sheet pins/child hierarchical labels. Local labels and
  local powers remain scoped to their sheet use. Net ties retain distinct
  nets. Qualified intent names retain their source sheet and KiCad's literal
  slash escaping; ambiguous aliases are not resolved arbitrarily.
- New `connectivity` reports `status: complete | partial`, `gaps` and `notes`;
  `coverage.connectivity_gaps` counts recorded gaps. Missing, unreadable,
  cyclic or ambiguous hierarchy, unresolved symbols and unsupported
  connectivity are partial, not passes. Bus/variable-label and hidden-power
  or internal-jumper semantics that are not modeled remain explicit gaps.
  A gap that belongs to one sheet use names it: `<file> [<instance path>]: ...`,
  with that use's designator where its instance record gives one.
- One cause is one gap. A child use that is missing, ambiguous or not the file
  its parent names is one gap, however many sheet pins lead to it and whatever
  sits below it; those pins and labels become open boundaries. On a child that
  is there, each sheet pin or hierarchical label that joins nothing is its own
  gap. A use listed under `unaudited_sheet_uses` is not also a gap. A sheet
  symbol with no UUID is one gap, whatever its child holds. A use that has
  hierarchical labels and no parent on record at all is one gap for the use
  (`sheet use <path> has hierarchical labels and no parent in this review`),
  not one per label.
- `coverage.unevaluated_subjects` now includes the connectivity gaps: it is
  unaudited uses, plus gaps, plus the subjects each rule could not evaluate.
  The count in `run_design_review`'s `circuit_checks_unevaluated` diagnostic
  is the same number. Any gap makes `run_design_review` INCOMPLETE.
  `run_design_review` also adds a `circuit_review_partial` diagnostic when the
  circuit audit is partial with nothing counted, so it never reads `complete`
  over a partial circuit audit.
- A root schematic with no UUID is one gap: instance records are keyed by it.
  Such legacy files, including roots written by Konnect before it wrote root
  UUIDs, now report `partial` / INCOMPLETE where the per-sheet audit reported
  findings. Opening the root schematic in KiCad and saving it writes the UUID.
- `connectivity.notes` lists joins that leave nothing unknown but are worth
  seeing. One exists today: a sheet symbol with several pins of one name ties
  their parent nets together through the child's label, as KiCad does.
  `run_design_review` repeats them as `circuit.connectivity_notes`.
- `unproven` now means an absence or exhaustive conclusion that unresolved
  connectivity could change. Crossing a successfully joined sheet boundary
  alone no longer causes it. Net-level entries can have `component: null`
  plus `net`; pin-level entries can add `pin`. Known positive conflicts are
  retained even when other connectivity is incomplete.
- Findings, interfaces, crystals and withheld conclusions add `origins`, each
  with `source`, `sheet_instance_path` and `sheet_name_path`. Singular subject
  origins retain `source`/`sheet_instance_path`; multi-origin and design-level
  results use the root source with `source_scope: hierarchy`. Net-level facts
  retain all participating origins. `run_design_review` preserves circuit
  findings' sources rather than replacing child sources with the root.
  One exception: `usb_pair_impedance` judges the design-intent record, so its
  findings carry the design-intent file as `source` and have no `origins`.
- Incomplete termination and pull-up inventories no longer expose an observed
  subset as a complete total. `total_ohms` / `effective_pull_up_ohms` become
  null where appropriate, with `observed_resistance_ohms` /
  `observed_effective_pull_up_ohms` and `connectivity_complete` describing the
  evidence. Crystal `computed_load_capacitance_pf` is null when its inventory
  is incomplete. Termination absence is `kind: none_observed`.
- Termination results list `candidates` and `observed_resistors`. Multiple
  direct or mixed/split candidates do not establish physical end assignment:
  `bank_assignment_requires_human` is true and the value rule needs a human.
  A single candidate's value is not presented as a mixed network's total.
  Existing electrical thresholds and permitted component traversal are
  unchanged; a known single invalid bank still produces its finding.
- What is proven low stays a finding. With several candidates, one bank below
  114 ohm makes its bus end too low whichever end that is. A bank here is a
  resistor directly across the pair, or the two halves of a split termination
  whose middle node is fully known. The finding carries `low_bank` (that
  bank's resistors), `upper_bound_ohms` and
  `bank_assignment_requires_human: true` in place of `total_ohms`. In this
  finding `kind` is the low bank's kind (`direct` or `split`), and `resistors`
  lists every observed candidate resistor, the other banks' included. Several
  candidates with no such bank (120 + 120, say) still need a human. On an
  incomplete bus, a single direct or split bank below 114 ohm is a finding
  too, because unseen parallel paths cannot raise it; a split bank counts only
  when its middle node is fully known. A selectable bank may be open, so it
  never counts as proven low.
- `power_tree.status` may be `partial` and adds `inventory_complete`.
  `present_in_schematic` is null for an unproven absence; an unseen source
  can have `source_kind: unproven`. Incomplete feedback topology produces
  `feedback.status: unevaluated` instead of a divider calculation.

Consumers must handle these nulls and partial states. Human review remains
necessary for physical bus-end assignment, datasheet-dependent checks and the
other existing `needs_human` items; the tool does not approve a board.

## Unreleased: pour widths and the measured routing preset

Creation row S6, first half (`docs/CREATION_HANDOFF.md`). No new argument.

- **`export_specctra_dsn`** with `widths_from_intent: true` (the default)
  leaves a net owning a copper pour at its effective class width, including
  when `pours: "omit"`. `intent_widths` reports `status: "not_widened"`, the
  unchanged `from_mm` and `to_mm`, and a reason. Copper-zone ownership, on
  any copper layer, determines this policy; rule areas and non-copper zones
  do not. Other current-bearing nets still widen as before. This does not
  verify the pour's capacity. With no design-intent record, or with
  `widths_from_intent: false`, DSN output is unchanged.
- **`route_specctra_dsn`** now explicitly defaults to 20 autorouter passes
  and an enabled optimizer; callers can still override `max_passes` and
  `optimizer_enabled`. It sends S5's measured preset: `scoring.via_costs`
  10, `scoring.default_undesired_direction_trace_cost` 1.0 (no raised
  direction penalty), both `optimizer.max_consecutive_failures_pass1` and
  `optimizer.max_consecutive_failures` 1,000,000, and
  `optimizer.improvement_threshold` 0.25 percent. The job API receives
  `0.25`; an equivalent Freerouting 2.5.0 command-line run must use
  `0.0025`, because the CLI scales fractions differently. Every sent
  setting is read back before routing; a missing or different value
  refuses the run. `effective_settings` includes these added values.

The existing `pours` default and choices are unchanged. Refill and KiCad
DRC remain necessary after routing; neither this preset nor the pour-width
policy certifies a board's current capacity or routing quality.

## Unreleased: route at the project's rules

Creation PR 16b (`docs/CREATION_HANDOFF.md`). Found by routing the owner's
reference board with Freerouting 2.5.0.

- **`route_specctra_dsn`** turns Freerouting's automatic neck-down off
  (`automatic_neckdown: false`); new `allow_neckdown` (default `false`) turns it
  back on. It also passes the project's copper-to-edge clearance
  (`copper_to_edge_clearance_um`) when the export's manifest beside the DSN
  records one, and Freerouting's retry width (`neck_width_um`: a connection that
  cannot be reached at its net's width is routed whole at that width) only when
  every net's floor (its class width, or its base width when widened to a
  current) is the same width. Freerouting applies the one retry width to any
  failed connection of any net, so with different floors it would take a wider
  net below its own; the retry is then off (`neck_width_um` 0 is sent) and
  `rules_applied.retry_width_um` is `null`, with
  `rules_applied.retry_off_reason` saying why. A project edge clearance of
  exactly 0.25 mm is sent as 250.001 um, because Freerouting 2.5.0
  reads 250 as its own default and skips the override. The result adds
  `rules_applied`.
- **`route_specctra_dsn` job settings use the names Freerouting 2.5.0 reads.**
  Its job API drops unknown keys without an error, and the camelCase names sent
  before (`maxPasses`, `jobTimeoutString`, `neckWidthUm`,
  `copperToEdgeClearanceUm`) were all dropped: the pass budget, job timeout,
  retry width and edge clearance never applied. They are now
  `autorouter.max_passes`, `job_timeout`, `neck_width_um` and
  `copper_to_edge_clearance_um`. Before the job starts, the settings are read
  back with Freerouting's `get_effective_settings`; any sent setting not in
  effect refuses the run, names the setting, and routes nothing. A Freerouting
  without `update_job_settings` and `get_effective_settings` is refused when
  settings are sent. Freerouting's fanout stage is now always off
  (`fanout.enabled: false`, also in `rules_applied.fanout_enabled`): in 2.5.0
  it necks tracks down at pins even with automatic neck-down off, and the SES
  importer refuses such tracks. The result adds `effective_settings` (each sent
  setting as in effect, by dotted name) and `optimizer` (`passes`,
  `early_stop`, `stop_reason`, `score_before`, `score_after` and up to 12 log
  lines, from `get_job_logs`; `null` when the log cannot be read).
  `stop_reason` also covers the optimizer's time limit and item limit.
- **`export_specctra_dsn`** grows each unplated-hole keepout (and each
  ringless, netless plated hole) by the project's `min_hole_clearance` less the
  smallest class clearance, so the router keeps the hole clearance; the result
  and the manifest record `hole_clearance_um`, and the manifest
  `supported_profile.hole_keepout_growth_um`. Before, a track could pass a hole
  closer than its 0.25 mm rule. A board whose footprints hold a rule area or
  zone, or draw on Edge.Cuts (a slot or cut-out), is now refused, naming the
  footprint (its Reference, else its UUID), whether or not it has pads: the DSN
  does not carry these yet, and leaving them out let the router cross an
  antenna keepout or a slot.
- **`plan_specctra_ses_import` / `apply_specctra_ses`** refuse an SES with any
  wire narrower than its net allows, naming the worst one: the class width, or
  for a net widened to its current its base width (`nets[].min_track_width_um`
  in the manifest). Manifests
  from before this release carry no class widths and are not checked. When a
  refused wire is exactly the narrowest floor on the board, the message names
  Freerouting's single retry width as the cause, not fanout or neck-down.
- **`export_specctra_dsn`** records each class's width and clearance
  (`classes`) and the project's `min_copper_edge_clearance`
  (`supported_profile.copper_edge_clearance_um`) in the manifest. New
  `widths_from_intent` (default `true`): each net with a design-intent current
  (`currents`, and rails with `max_current_a`) is widened to the IPC-2221 width
  for that current on the stack's worst signal layer, never narrowed (a net
  whose rule has no track width is left as it is, so the export still refuses
  it as incomplete, and the list shows it as `not_widened`); the result
  and the manifest list them under `intent_widths`. An unusable design-intent
  record now refuses the export unless `widths_from_intent` is `false`.

## Unreleased: Freerouting version policy

Creation rank 32 part 2 (B34, D24; `docs/CREATION_HANDOFF.md`). Additive.

- `check_freerouting` adds `version_policy` to every answer: `recommended_version`,
  `recommended_jar`, `recommended_url`, `recommended_sha256` (GitHub's release
  digest), `reason` (measured by `cargo xtask freerouting-bench`, see `DEV.md`),
  `measured`, `installed_version` with `installed_version_basis` (the JAR's
  `--version` output, else its file name), `matches_recommended`,
  `sha256_matches_release` (checked only when the versions match) and `warning`
  (`null`, or what differs and how to get the recommended release). A
  different version still routes; the warning does not block anything.
- The `--version` probe runs headless, with the GUI, telemetry and analytics
  off, and in its own temporary `user.home`. Before, Freerouting 2.1.0 opened its
  window after printing the version and the probe timed out, so a working
  install read `available: false`. A probe that prints a Freerouting version
  line now counts as `version_checked` even when the JAR then exits 1 (2.1.0
  does, because no board was given), unless the output after that line shows a
  Java exception trace or a Freerouting ERROR line other than the complaint
  that no board was given. Then `available` and `version_checked` are false and
  `version_output` holds the crash.
- If the probe's scratch folder cannot be made, the JAR is not started:
  `available` and `version_checked` are false, and `note` names the error.
  The probe also removes every inherited `FREEROUTING__*` variable and points
  `XDG_*`, `APPDATA` and `LOCALAPPDATA` into the scratch folder. The native MCP
  probe (`freerouting_mcp.rs`) is isolated the same way since #57.
- Versions compare by their numbers, so `freerouting-2.5.jar` is the
  recommended 2.5.0 and its digest is checked. A pre-release such as
  `2.5.0-SNAPSHOT` keeps its suffix in `installed_version` and is never
  `matches_recommended`.
- `setup`'s download step and `version_policy` text name the recommended
  release instead of "the latest 2.x".

## Unreleased: Specctra DSN for real boards

Creation PR 16 (`docs/CREATION_HANDOFF.md`). No tool arguments change.
`export_specctra_dsn` accepts more boards and writes some existing ones
differently; `plan_specctra_ses_import` and `apply_specctra_ses` accept the
matching manifests. Old manifests (two layers, front side) still import.

- **Copper layers:** 2 to 32 in stack order (`F.Cu`, `In1.Cu`…, `B.Cu`).
  A KiCad `power` layer is written as a Specctra `power` layer, which the router
  keeps tracks off. `jumper` layers, gaps in the inner numbering and odd counts
  are refused. Locked tracks may sit on any copper layer; a locked through via
  is accepted whatever the stack. Manifest: `layers[].dsn_type`,
  `supported_profile.copper_layers` is the real count.
- **Back-side parts:** written as front placements whose pads sit at their
  true board positions on B.Cu (the file already stores them mirrored), so the
  router never mirrors anything. Manifest: `components[].kicad_side`, and
  `supported_profile.component_side` is `front_and_back` when any part is on
  the back. KiCad's native exporter is not adopted for such boards; `prefer`
  falls back to the Rust exporter and `require` refuses.
- **Pad orientation fix:** a pin's `rotate` is now the pad angle relative to
  its part. It was the board-space angle, so a part turned 90° or 270° had its
  non-square pads turned twice in the router. DSNs of such boards change.
- **Placement angle fix:** placements are written with angles in [0, 360),
  and the SES importer compares directions. Freerouting writes a `-90`
  placement back as `270`, so every board with a part at a negative angle was
  refused as "SES changes placement"; older manifests still import.
- **Drill offset fix:** `(drill d (offset x y))` now moves the padstack copper.
  It was ignored (the exporter looked for the offset on the pad), so offset
  copper sat on its hole. A pad-level `offset`, which KiCad does not write, is
  refused.
- **Pads:** `connect` pads are SMD pads; an SMD pad may be on either outer layer
  of either side; plated slots (`drill oval`) are accepted. Repeated pad numbers
  get pins `NUMBER@1`, `NUMBER@2` and empty ones `@1`, `@2`; the manifest keeps
  the KiCad number in `pad_number`. Pads with no copper are skipped.
- **Holes and copper graphics:** unplated holes, and plated holes with no ring
  and no net, are image keepouts on every copper layer. Copper graphics and
  visible copper text, on the board and in footprints, are keepouts that cover
  them; they were silently invisible to the router before. Copper dimensions
  and images are refused. Manifest: `supported_profile.copper_graphic_keepout_count`.
- **New `pours` argument** (`fixed` default, or `omit`): `omit` leaves copper
  pours out of the DSN so the router can route through their area, as the
  usual autoroute-then-refill workflow does; rule areas stay. The manifest
  still counts the pours (`zone_plane_count`) and says `pours_omitted`; the
  importer checks the board kept them. Refill zones and run DRC after
  `apply_specctra_ses`. KiCad's native exporter always writes pours, so
  `require` is refused with `omit` and `prefer` uses the Rust exporter.
- **SES repeats:** `plan_specctra_ses_import` and `apply_specctra_ses` apply an
  exact repeat (same net, layer, width and geometry) once and report
  `duplicates_skipped`, where they used to refuse the whole SES.
- **Padless footprints** (a footprint with no pads) are not placed in the DSN;
  counted in `supported_profile.footprints_without_pads`. Their copper
  graphics and text still become keepouts (board level, turned and moved with
  the part), counted in `copper_graphic_keepout_count`; their rule areas and
  Edge.Cuts graphics are refused (see the 16b entry above).
- **Board names** with spaces, quotes or parentheses are written as DSN tokens
  with `_` (`sonde_xilinx.kicad_pcb`); the SES importer accepts that name as
  the base design.

## Unreleased: circuit-aware review (`audit_circuit_design`)

Creation rank 29 (`docs/CREATION_HANDOFF.md`). The `design_review` toolset gains
`audit_circuit_design(schematic, board?)`, and `run_design_review` runs it. It
automates the schematic- and placement-level items of the owner's layout
checklist (sections 2, 6, 8, 9) and reads the design-intent rails (`source_ref`)
and regulator feedback dividers. Existing tools keep their arguments and
results; new fields only.

- **Findings** carry `checklist` (the item) and `rule` (the check that fired),
  plus `evidence`. Categories are `circuit`.
- **`checks`** lists every rule as `ran`, `needs_human` (every subject needed a
  datasheet or other human input), `no_subjects` (nothing to examine, or only
  subjects outside the rule's remit, with the skip count) or `not_run`
  (`no_board`, `no_design_intent`), with examined/passed/finding/skipped/
  needs_human/unevaluated counts. The top-level `needs_human` lists checklist
  items no tool here judges and, with a `rule` and `subject`, each subject a
  rule could not judge; `unproven` lists absences withheld because the net
  continues on another sheet or a CAN bus passes a multi-pin choke.
- **Sheets and parts.** A sheet used more than once is audited once per use, with
  designators read from each symbol's `(instances)` record; findings carry
  `sheet_instance_path`. Uses that cannot be read that way are listed under
  `unaudited_sheet_uses`. Parts marked `dnp` or `on_board no` are left out of
  every rule and listed under `unfitted_parts` (a count and the first 25).
  `coverage` gains `needs_human_subjects`, `unaudited_sheet_uses` and
  `unfitted_parts`, and the body gains `sheet_instances`.
- **`run_design_review`** adds `audits.circuit_design` and `design_review.circuit`
  (status, rules run and not run, unevaluated subjects, `needs_human` and its
  subject count, unaudited sheet uses, unfitted parts). Subjects the audit could
  not evaluate, with or without a board (a part missing from the board, an
  unrouted sense net, an unreadable termination value, a sheet use it did not
  audit), add the diagnostic `circuit_checks_unevaluated`, so the verdict is
  INCOMPLETE. Subjects that need a human do not. The verdict text is unchanged: LOOKS GOOD does not speak for `needs_human`.
- An unusable design-intent record makes the review INCOMPLETE, as for `audit_trace_current`.

## Unreleased: zone fill state on DRC, and the other long results paged (minor release)

Rank 3 leftovers (`docs/CREATION_HANDOFF.md`, C24 and A30). No argument is
removed. New result fields and two default changes:

- **`run_drc`, `get_drc_violations`**: new `zone_fill_state` (`fresh`, `stale`
  or `unknown`) and `zone_fill_check` (its `method`, `copper_zones`, and when
  compared `zones_differing`, `differing_zones`, `violations_cleared_by_refill`,
  `violations_added_by_refill` and up to 10 examples each way). New argument
  `check_zone_fills`, default **true**: when zones are not refilled and the board
  has copper zones, a second, analysis-only DRC with `--refill-zones
  --save-board` runs on a private copy of the board and its `.kicad_pro` and
  `.kicad_dru`, and the fills are compared. That doubles DRC time on such boards;
  pass `false` to skip it (`unknown`, `not_checked`). The board is never written.
  Zones are paired by `uuid`, or `tstamp` on a KiCad 6/7 board, then by net,
  layers and outline (`zones_compared`); a zone nothing pairs makes the state
  `unknown` (`zones_unpaired`, `reason`), never `stale`. Each `differing_zones`
  entry names the zone's `id`. Copper zones inside footprints are counted
  (`footprint_zones`) but kicad-cli's refill does not fill them, so they make
  the state `unknown` (method `not_comparable` when they are the only copper
  zones, which runs no second DRC; also with `refill_zones: true`). The
  violation counts leave out `lib_footprint_issues` and `lib_footprint_mismatch`
  (`rules_not_compared`): the private copy has no library tables, and a refill
  cannot change them. `source_evidence` in a DRC baseline and in a report-write
  failure carries the same `zone_fill` object, and `save_check_baseline` and
  `compare_check_baseline` take `check_zone_fills` for a board (an ERC baseline
  refuses `false`).
- **`batch_place_components`**: each `placed` entry is now compact by default
  (`reference`, `value`, `footprint`, `lib_id`, `uuid`, `unit`, `x`, `y`,
  `rotation`, `mirror_x`, `mirror_y`). Pass `detail: "full"` for the previous
  entry; compact leaves out `schematic`, `datasheet`, `unit_count`, `added`,
  `fields`, `flags`, `units`, `project` and the instance paths. An unknown
  `detail` is refused before anything is placed. `outcome.retry.item_indexes`
  lists at most 1,000 failed indexes; past that, `item_indexes_total` and
  `item_indexes_truncated: true` say so, and the lists are cut to leave room
  for it.
- **Batch edits** (`batch_place_components`, `batch_connect_to_net`,
  `batch_connect_pins`, `batch_add_wire`, `batch_add_no_connect`): a list that
  would pass the size cap is cut, failures and errors first. Only then do
  `truncated_lists` (`{list: {shown, total}}`) and `hint` appear; the counts
  (`placed_count`, `added_count`, `connected_count`, `added_wires`, `outcome`)
  stay whole. A result that fits is unchanged. The edit has already happened, so
  there is no `offset`; the saved schematic holds every change.
- **`update_pcb_from_schematic`**: `changes` is paged, new `limit` (default 100)
  and `offset`, with `change_count`, `shown`, `offset`, `limit`, `truncated` and,
  when cut, `next_offset` and `hint`. A dry run pages the same plan: call again
  with `offset` and the same arguments, and check `plan_revision`. An apply has
  no `next_offset`. `diagnostics`, `unassigned_footprints`, `orphan_footprints`,
  `deleted_footprints` and `copper_changes` share at most half the budget and are
  cut through `truncated_lists`. `coverage` counts every item. A caller that read
  every change of a large plan in one call must now follow `next_offset`.
- **`validate_for_manufacturing`**: `issues` is paged, new `limit` (default 100)
  and `offset`, with the same paging fields, plus `issue_count` and
  `issues_by_severity` over every issue. The verdict and `summary` still read
  them all. Issues are now sorted, most severe first and then by text, so the
  order no longer follows the checks or kicad-cli's report. New
  `issues_fingerprint` is the same on every page of one result; a page with a
  different one came from a changed board or DRC.
- **`get_component_list`**: paged through the shared list shape, new `limit`
  (default 500) and `offset`; `count` is still every footprint, and `shown`,
  `offset`, `limit`, `truncated` and `next_offset` are new.
- **`query_traces`**: new `offset`. A page also ends at the size cap before
  `limit` (`byte_capped`, `next_offset`, `hint`). `count` is still the segments
  shown and `total_matches` all of them.
- **Every paged result** (the tools above, `run_drc`, `get_drc_violations`,
  `run_erc`, `compare_check_baseline` and the tools that use the shared list
  shape): an `offset` above 0 that is at or past the end of the list now adds
  `offset_past_end: true` and a `hint` naming the total, so a stale
  `next_offset` is not read as the end of the list. The page is still empty and
  not an error.

## Unreleased: board construction tools

Rank 21 (`docs/CREATION_HANDOFF.md`, #48). The `pcb_board` toolset gains
`set_footprint_lock`, `add_rule_area`, `list_zones` and `delete_zone`.
`add_board_outline` gains a polygon mode: `points` instead of x1, y1, x2, y2
(no longer required), each corner optionally with `arc_mid` to make the next
edge an arc. The rectangle mode is unchanged. A polygon is refused if any edges
cross or touch; arcs are intersected exactly. Its result carries `bbox`, which
includes each arc's bulge.

The three writers preview by default and apply only with the preview's
`revision`. A revision that does not match is refused as `stale_target` with
reason `revision_mismatch`, and the refusal names no revision: preview again to
get one. `delete_zone` refuses a name or a UUID that more than one zone carries
(`ambiguous_target`) before anything is written. `add_rule_area`'s default
keepout is KiCad's: tracks, vias and pads forbidden; copper pours and
footprints allowed.

## Unreleased: inline layer and library-item renders, difference image

Creation rank 25 (`docs/CREATION_HANDOFF.md`).

- **`compare_visual_baseline` with `inline_diff: true`** now returns a
  generated difference image in its image block instead of the current
  full-sheet render. Drawing present now but not in the baseline is green
  (`#00a000`), drawing removed is red (`#dc0000`), drawing in both but in a
  different colour is orange (`#e68c00`), unchanged drawing is the current
  render faded to a quarter of its contrast, and a 2-pixel blue (`#005aff`)
  box surrounds the changed bounding box. The JSON gains `diff_image` with its
  dimensions, byte count and this legend; every other field is unchanged, and
  so are the drift metrics and threshold. A caller that wants the current
  render calls `render_schematic_png` with `inline: true`. The image is an
  extra: when it would exceed 16,777,216 pixels, 8000 px on a side or
  3,750,000 PNG bytes, there is no image block, `diff_image` is `null`, and
  `warnings` gains a `diff_image_skipped` entry with the reason and a baseline
  `width_px` that fits. Status and metrics are returned either way.
- **Inline image budget.** Each inline image from `render_board_layers`,
  `render_library_item`, `render_schematic_png` with `inline: true`, and the
  difference image above is held to the Claude API's per-image limits: at
  most 8000 px on a side and 3,750,000 PNG bytes (about 5 MB once
  base64-encoded). Over the budget the render tools return an error that names
  the limit and the remedies (a lower `width_px`, a narrower `region`, or
  `inline: false` with `output`), and the path of any PNG already written.
  A whole page that would be over 8000 px tall is refused before it is
  rasterized, with a `width_px` that fits inline. For `render_schematic_png`
  this is new: it used to return an inline image of any size. File-only output
  keeps the 8192 px cap, so baselines do not change. `get_board_2d_view` is
  outside the budget.
- **New `render_board_layers`** (`pcb_export`): `board` and a non-empty
  `layers` list are required. A layer is named by its canonical name or its
  user name; kicad-cli receives the canonical name and `layers` in the result
  is the list as asked. A layer the board does not declare, a name that matches
  two layers, or a canonical name that another layer carries as its user name
  is refused. It plots the saved file with `pcb export svg` in KiCad's built-in
  default colour theme (`--theme _builtin_default`) unless `black_and_white`.
  Without `region` the page is the board-edge bounding box;
  `region: {x, y, width, height}` is in board mm
  and must lie on the drawing sheet. `width_px` 1..=4096 (default 1600);
  output height at most 8192 px and area at most 16,777,216 pixels.
  `inline` defaults to true; `output` also writes the PNG and is required
  when `inline` is false.
- **New `render_library_item`** (`library`): `library` is a `.kicad_sym` file
  (with `name`, optional `unit`, `body_style`, `include_hidden_pins`), a
  `.pretty` directory (with `name`) or one `.kicad_mod` file (`name`
  optional), with optional `layers` and `black_and_white` for footprints.
  Footprint `layers` must be KiCad layer names, canonical (`F.SilkS`) or
  KiCad's default user names (`F.Silkscreen`), and a footprint `name` must be
  a bare name, not a path. An option for the other kind is refused unless it
  is `null` or its documented default. Footprints plot in the same pinned
  theme. The metadata lists the symbol's units and whether it has a De Morgan
  body. Same size caps and delivery options as `render_board_layers`, with
  `width_px` defaulting to 800.

## Unreleased: import a part from local files

Rank 33 (`docs/CREATION_HANDOFF.md`). The `integration` toolset gains
`import_library_part` (with #50's `render_library_item`, `library` reaches
the router's 20-tool cap; load `integration` to call it). Nothing existing changes shape. `check_symbol_footprint`
now shares its comparison with the importer, and its output is unchanged.

The tool writes `<project_dir>/<library>.kicad_sym`, `<library>.pretty/<footprint>.kicad_mod`
and, with `model_file`, `<library>.3dshapes/<model>`, and registers the library as
`${KIPRJMOD}/…` in the project's `sym-lib-table` and `fp-lib-table`. The default
`library` is `imported_parts`. A preview is the default; `dry_run: false`
needs the preview's `expected_revision` (`sha256:` over every planned write,
reused file and blocker). Blockers: `symbol_exists`, `footprint_exists`,
`model_exists`, `nickname_taken`, `library_already_registered`,
`library_disabled`, `symbol_library_unusable`, `lib_table_unusable`,
`target_is_a_symlink`, `target_has_wrong_type`, `target_case_mismatch`.

An identical footprint or model already at its target is reused, not a
blocker: `footprint.action` and `footprint.model.action` are `create`,
`reuse_identical` or `blocked`, and the apply result names a reused footprint
in `footprint_reused` (as `model_reused` for the model). A kept model
reference reports `embedded` or `embedded_file_absent` for a
`kicad-embed://` path. With `model_file`, embedded models that only the
replaced references used are removed and listed in
`footprint.model.embedded_models_removed`. A commit refused before anything
was written is `plan_blocked` with a `transaction_refused:` or
`cannot_create_folder:` reason.

## Unreleased: `run_design_review` reads a DRC baseline

PR 15 follow-up (`docs/CREATION_HANDOFF.md`). `run_design_review` takes an
optional `baseline`: the name of a DRC baseline that `save_check_baseline`
stored for the same board. Without it nothing changes, apart from a new
`design_review.baseline` field that is `null`.

With it, DRC is matched with the baseline by PR 15's stable keys. Only new
violations, severity increases and violations in a category the baseline did
not report count as findings; each carries `baseline_change` (`new`,
`severity_raised` with `baseline_severity`, or `not_compared`) and
`baseline_key`. Unchanged, lowered and resolved ones are counted under
`design_review.baseline`, which also names the baseline (`name`, `path`,
`revision`: the SHA-256 of the stored file, `created_utc`) and carries
`warnings` such as `options_differ`. `drc` keeps the run's absolute counts, and
the verdict ends with the comparison, for example `(DRC counted against
baseline 'pre-route': 1 new, 1 unchanged, 1 resolved)`. A missing, damaged or
other-board baseline, or `baseline` without `board`, is refused before anything
runs. When DRC cannot run, the review is INCOMPLETE as before and `baseline`
says `not_compared`. The review runs no ERC, so ERC baselines do not apply.

## Unreleased: ERC and DRC baselines

Creation PR 15 (`docs/CREATION_HANDOFF.md`). The `verification` toolset gains
`save_check_baseline`, `compare_check_baseline` and `list_check_baselines`.
Nothing existing changes shape; `run_erc` and the baselines now share one ERC
entry point, so both refuse a sub-sheet the same way.

Baselines live at `<project_dir>/.konnect/baselines/erc/<name>.json` and
`.../drc/<name>.json` (`schema_version` 1), beside the visual baselines'
`<sheet>.png`/`<sheet>.json`. Names are `[A-Za-z0-9._-]`, up to 64 characters,
not starting with `.`. A violation's key is a hash of the check, DRC category,
rule, ERC sheet and sorted item identities; severity, prose and positions are
not in it. Repeats get `~2`, `~3`. A compare re-keys the stored violations with
the running binary's rule, so a later key change cannot mismatch old files.

## Unreleased: layout quality audit

Creation work after PR 16 (`docs/CREATION_HANDOFF.md`). The `design_review` toolset
gains the read-only `audit_layout_quality(board, …)`. No existing tool, argument or
result changes. `audit_trace_current`'s sizing helpers became crate-visible so the new
audit reuses them; its own result is unchanged.

`completion.complete` is `true`, `false` or `null`: `null` means open nets own a zone with no saved
fill, so the gate could not judge them (`completion.status` is `partial`, with a `reason`).

## Unreleased: honest manufacturing review and trace current audit

Creation PR 11 (`docs/CREATION_HANDOFF.md`). The `design_review` toolset gains
`audit_trace_current(board, default_temp_rise_c?)`. Existing tools keep their
arguments; their results and some verdicts change:

- **`audit_manufacturing`** no longer emits "possible silkscreen overlap" for
  footprint anchors under 1 mm apart, and no longer reads `min_trace_width` from
  the board's `setup` (KiCad 6+ never writes it). It now checks track widths, via
  drill, diameter and annular ring, through-hole drills and plated pad rings,
  via-in-pad on SMD pads, track-to-track acid traps and the `.kicad_pro` DRC
  minimums against the fab, so a board that passed before can now fail. New
  fields: `fab_limits` (each value with its `source`), `checks`,
  `delegated_to_drc`, `not_checked`, `items_unreadable`, and `location` on
  geometry findings. `fab_house` has no schema default: omitted, the design-intent
  fab target's house is used, else `jlcpcb` as before. The design-intent record's
  own minimums replace the built-in table for that house.
- **`audit_decoupling`** takes power pins from KiCad's `power_in` type; a
  `VCC`-style name counts only on a pin typed `passive` or `unspecified`. A typed
  `power_in` pin with an unusual name is now audited, a typed `input` named
  `VREF` no longer is, and pins on ground nets and power symbols are skipped
  (`ground_pins_skipped`). Findings carry `classified_by`; the result adds
  `power_pins_by_rule` and `capacitors_by_rule`.
- **Capacitor and value classification** (`audit_decoupling`,
  `audit_power_rails`, `run_design_review`): a capacitor is a `Device:C`-style
  library symbol, else a `C<digit>` reference, so `CR1` is no longer one. Values
  go through one SI parser (`100n`, `4u7`, `0.1µF`, `10uF/25V`); `µ` values now
  count as bulk. `audit_power_rails` adds `rails_by_rule`, `capacitors_by_rule`
  and `capacitor_values_unparsed`. `score_placement`'s decoupling families read
  values through the same parser, so `0.1µF`, `1 µF` and `100nF/50V` now match
  their family.
- **`run_design_review`** with a board also runs `audit_trace_current`. Its
  findings join the verdict under audit `trace_current`, and
  `design_review.trace_current` says whether it ran. No record, or no currents
  in it, is `not_run` and does not make the review incomplete; an unusable
  record is a failed audit and does.

## Unreleased: project checkpoints and edit readiness

Creation PR 14 (`docs/CREATION_HANDOFF.md`). The `project` toolset (starter kit)
gains `create_checkpoint`, `list_checkpoints`, `restore_checkpoint` and
`get_edit_readiness`. Nothing existing changes shape. `snapshot_project`'s
description no longer calls its PDFs a checkpoint: they cannot be restored.

Checkpoints live at `<project_dir>/.konnect/checkpoints/<id>/` (a `manifest.json`
with a SHA-256 per file, and `files/`). Captured: `.kicad_pro`, `.kicad_sch`,
`.kicad_pcb`, `.kicad_dru`, `.kicad_sym`, `.kicad_mod`, `sym-lib-table` and
`fp-lib-table`, recursively, skipping hidden folders (including KiCad 10's
`.history`), `*-backups`, lock and autosave files, `.kicad_prl` and symlinks.
Files must be UTF-8. `restore_checkpoint` previews by default and applies only
with `dry_run: false` and the preview's `expected_revision`; it is refused while
a target has a KiCad lock or is open over IPC, while the project lock
(`~<name>.kicad_pro.lck`) is present, while a transaction journal is pending, or
for a board seen live earlier in the session. It never deletes files.

## Unreleased: complete rule edits and revision-bound custom-rule routing (minor release)

Creation PR 13 continuation, [#38](https://github.com/yuvaltal912-sys/Konnect/pull/38).

- **`create_custom_drc_rule`** accepts either the existing `constraint` / `minimum_mm`
  shorthand or `rule`, one complete KiCad `(rule ...)` statement. The two forms
  cannot be mixed. General conditions, assertions and calculator expressions are
  compiled by KiCad. **`edit_custom_drc_rule`** replaces one uniquely named rule in
  place; its replacement must keep the requested name. **`delete_custom_drc_rule`**
  removes one uniquely named rule. Both retain unrelated bytes, comments and rule
  order; deleting the last rule retains the version header and comments.
- All three preview by default. Apply requires `dry_run: false` and the exact
  `expected_plan_revision` from the same board/project/rule snapshot and candidate.
  Raw rules allow readable names up to 256 UTF-8 bytes; the numeric shorthand
  retains its 80-character ASCII name restriction and whole-nanometer range.
  Documents are bounded to 512 KiB, 128 rules and nesting depth 64. Duplicate names,
  malformed/trailing statements, reserved probe names, NUL and unresolved `${...}`
  substitutions refuse. Rules are reparsed after editing to prove that unrelated
  statements retained their meaning and order, including around comments.
- Native validation includes every condition **and assertion** in the probe
  condition: KiCad can otherwise ignore a failed assertion compilation while
  returning success and loading a separate probe rule. Target DRC still runs on
  a private saved-board/project copy. It requests all severities and reports
  included severities and ignored checks. This is syntax/loading evidence and a
  saved snapshot, not a live-board or manufacturing acceptance claim.
- Writes check board ownership, board and root-schematic locks, saved project
  ambiguity and revisions again before mutation. Conditional atomic writes and
  independent saved-byte readback remain required. A no-op apply also rechecks
  the original rule bytes. Successful responses add `operation`,
  `unrelated_rules_preserved` and `readback`; uncertain writes identify the actual
  create/edit/delete operation and require inspection before retrying.

**DSN/SES profile and migration:**

- `export_specctra_dsn` accepts a saved custom-rule file only when its rules are
  unconditional clearance/track-width minima expressed as numeric millimeters.
  Each minimum is rounded upward to the micrometer export grid and applied as a
  lower bound on every live class, preserving larger preferences and refusing
  incomplete or invalid live fields. Conditional, layer/severity, assertion,
  other-constraint and arithmetic-bound rules remain explicit export refusals.
  They can still be authored through the rule writer. With a custom-rule file,
  `native_bridge_mode: require` refuses; `prefer` and `disable` use the Rust
  projection. An empty version-only rule file is still captured as a rule file.
- Production exports include additive `routing_context` metadata in the manifest:
  exact saved project/rule presence and byte hashes, and the original live
  effective-netclass hash. Native adoption preserves it. Exactly one PCB must be
  open because the netclass IPC command has no document header. Saved/live state
  is checked again during export, planning and application. Older manifests must
  be re-exported when a saved project or rule file exists; removing metadata or
  flipping the profile flag does not bypass the checks. Older server versions
  can refuse the new manifest field and should not be used to import it.
- `plan_specctra_ses_import` remains read-only and does not run DRC. It verifies
  the captured revisions and custom width bounds. `apply_specctra_ses` preserves
  its live commit followed by verification/compensating-deletion workflow. Its
  description now states that ordering correctly. Receipt identities must be
  disjoint from every original board UUID, including footprints and pads. IPC
  copper identities must match the source and serialized candidate inventories. DRC sees a private candidate with the captured `.kicad_pro`/`.kicad_dru`,
  never arbitrary siblings of the requested candidate output filename.
- Custom-rule application requires a complete, clean PCB/unconnected-item report,
  all severities including exclusions, and proof that required clearance/width
  checks were enabled. Non-clean, missing or suppressed evidence refuses the
  result and compensates the created items. Only exact observed restoration
  establishes rollback; commit or recovery uncertainty returns
  `mutation_outcome_uncertain`. Other writers' changes are preserved.
- The SES result's `ipc_readback` changes from `exact_count_match` to
  `exact_identity_and_count_match`. DRC adds explicit source, scope, category
  coverage, included severities and ignored-check keys. Parity is not requested,
  so `schematic_parity_violations` is now null rather than an unmeasured zero.
  Zones are not refilled and external libraries are not copied. Without a custom
  rule file the existing report-nonclean-results contract remains; callers must
  inspect the engineering result, source and coverage before claiming readiness.

## Unreleased: schematic mirroring, component flags and title blocks (minor release)

Creation PR 6 (`docs/CREATION_HANDOFF.md`).

- **`rotate_schematic_component` accepts `mirror: "x" | "y" | "none"`.**
  `rotation` is now optional; supply at least one of `rotation` or `mirror`.
  A mirror-only call preserves each placed unit's rotation. An omitted mirror
  preserves each unit's existing reflection; `"none"` clears it. The requested
  reflection applies to every resolved placed unit of the reference. KiCad's
  `x` reflection reverses screen Y; `y` reverses screen X. Field positions and
  no-connect markers follow their symbols/pins, and junctions are re-judged.
  Connected wires remain in place, so query pins and recheck connectivity after
  a transform that moves endpoints.
- **`edit_schematic_component` accepts boolean component attributes** `dnp`,
  `in_bom`, `on_board` and `exclude_from_sim`. These apply to all resolved placed
  units, even when `unit` selects one unit's field-text placement. Omitted flags
  retain their saved values. Invalid supplied values refuse before sibling
  edits are written. Component observations expose saved attributes in a
  `flags` object at component and per-unit level. A null `exclude_from_sim`
  means the legacy token is absent; that absence is preserved unless changed.
- **New components inherit library attributes.** Single, batch and power-symbol
  placement copy the resolved symbol's flags, including inherited library
  defaults. Absent flags keep KiCad's standard defaults. This can change BOM,
  board or simulation inclusion for a library symbol that explicitly excludes
  itself; inspect the placed component instead of assuming inclusion. Adding
  another unit to an existing component retains that package's consistent flag
  choices. Conflicting saved inclusion choices must be reconciled before adding
  another unit.
- **New tool `set_schematic_title_block`** (sch_hierarchy toolset) edits one saved
  sheet's `title`, `date`, `revision`, `company` and `comments`. Supply at least
  one metadata field. Comments, when supplied, are a nonempty object keyed by
  strings `"1"` through `"9"`; omitted fields and comment indices
  remain unchanged, and an empty string clears a supplied entry. `revision`
  maps to KiCad's `rev` node. The tool preserves unrelated source, checks the
  prospective update, writes through the revision/lock boundary, and reports
  independent saved-file readback. Duplicate or malformed title-block metadata
  is refused rather than resolved by guesswork. It requires one explicit
  schematic root; unsupported `#` comment lines are refused before locating
  edit spans, so a commented example cannot be mistaken for the live header.

## Unreleased: placement routing objectives and pad-level proximity (minor release)

Creation PR 8 (`docs/CREATION_HANDOFF.md`). `score_placement` remains read-only
and reads one exact live snapshot or its disclosed saved-file fallback.

- **New argument `max_net_references`**, integer 2–256, default 8. Routing
  estimates include named nets spanning at least two distinct references up to
  this limit. Nets above it and single-reference nets are counted as policy
  exclusions; unassigned pads are reported separately. Net identity uses names,
  and pad positions are board coordinates including footprint transforms.
- **New `routing_metrics`** describes a deterministic Euclidean minimum spanning
  tree over pad sites on each eligible net. `wirelength_mm` sums straight MST
  edges; `proper_crossings` counts strict interior intersections between edges
  on different nets. Endpoint touches and collinear overlaps are excluded.
  Physically separate same-number pads remain separate sites. These are planar
  placement proxies: existing copper, layers, routed length, actual unrouted
  connectivity, shorts and DRC are not evaluated by this metric.
- **Numeric scores now include routing deductions.** Wirelength costs
  `ceil(20 × total_MST_length / (edge_count × board_diagonal))`, capped at 20;
  crossings cost 2 points each, capped at 20. Empty eligible edge sets cost 0.
  Raw metrics remain available for same-topology comparisons despite integer
  rounding/caps. These advisory weights are not calibrated engineering limits.
  Hard failures and outline status still determine `verdict`; the numeric score
  cannot override them. A score that was 100 can now be lower without a new
  geometric defect.
- **New `score_incomplete` and `decoupling_coverage`** disclose missing source,
  ambiguous identities, unavailable normalization, work-budget exhaustion and
  unproven associations. Unavailable routing aggregates or deductions are null,
  not trustworthy zeroes. Bounded diagnostic samples have separate truncation
  markers; sample truncation does not truncate exact aggregate calculations.
  A scalar score with incomplete evidence is not proof of improvement. Legacy
  placement previews retain their diagnostic plan but block applying a claimed
  improvement when either score is incomplete.
- **Decoupling distances use matching pad anchors**, replacing capacitor
  courtyard-center to IC courtyard-edge distances. Associations disclose pad
  numbers, both positions, qualifying net, fanout and association basis. A
  same-net non-ground pair within its capacitor-family limit can qualify as
  `pin_adjacent` even on a high-fanout rail; a farther pair needs bounded fanout,
  otherwise it remains unproven. Family limits remain 2.5/5/10 mm. These are
  proximity/association heuristics, not proof of power-pin role, datasheet intent
  or routed current-loop length.
- **Connector filtering checks every named capacitor terminal net** against an
  accessible matching connector pad, using the worst nearest-pair distance.
  Eligibility uses footprint mounting side and the index's through-stack flag;
  unusual pads authored on the opposite side from their footprint are not
  separately layer-validated. One nearby terminal or a nearby
  courtyard cannot waive a distant other terminal. Witness counts/truncation
  remain distinct from the complete distance evaluation.
- **Existing row planners are unchanged.** A mechanical courtyard-based row can
  now be blocked by the better pad/routing judge. This does not add autonomous
  placement/routing, pin-aware row planning or wider outline support to legacy
  planners. Their before/after comparisons use the default fanout policy of 8;
  do not compare those scalar scores with a custom-policy scoring call.

## Unreleased: library correctness (minor release)

Creation PR 10. New `edit_symbol` edits metadata only in an explicit
`library_path` / `symbol_name`, preserving geometry and property positioning.
Optional `value`, `reference_prefix`, `footprint`, `description`, `datasheet`
and `keywords` are strings; omitted entries remain unchanged. Empty strings
clear fields, except a reference prefix must remain nonempty. Existing file
writes are revision-checked and independently read back. Placed symbols still
need `update_symbols_from_library` to refresh their embedded definitions.

`create_symbol` adds `footprint`, `description`, `keywords`, escapes metadata,
refuses duplicate names and checks existing library structure before append.
`delete_symbol` uses direct-child spans (tabs, quotes and CRLF supported), and
refuses deleting a definition used as an inheritance base.

New `check_symbol_footprint` compares the effective symbol's pin identifiers
against an explicit footprint file. Missing and extra pads yield `fail`;
unresolved inheritance or absent/unreadable identifiers yield `incomplete`.
Repeated pin/pad numbers are sets, and unnumbered mechanical pads are ignored.
A match proves identifier compatibility only, not a physical datasheet pin map.

Both library searches now rank exact names, prefixes, substrings, then metadata
matches. Symbol descriptions/keywords and footprint descriptions/tags participate;
all query words must match. Footprint search adds `project_dir` like symbol search.
Project nicknames override global nicknames. `limit`/`offset` paging reports full
`total_matches`, `truncated` and `next_offset`; `count` is now all matches rather
than only returned items. `skipped_libraries`, `skipped_library_count` and
`search_complete` disclose unreadable discovered entries. This does not certify
that a missing or invalid library table registered all intended libraries.

## Unreleased: schematic-to-PCB replacement and copper sync (minor release)

Creation PR 9b. `update_pcb_from_schematic` still defaults to a live-board dry
run and requires its exact `expected_plan_revision` to apply in one undo commit.
A changed footprint ID now plans an `update` with `replace_with`, rather than
always producing `footprint_id_changed`. The typed library refresh path rebuilds
library-owned content while preserving footprint KIID, position, angle, side,
lock, schematic identity and instance overrides. Schematic fields override the
new library's defaults even when they matched the old board already.

Replacement preparation runs during preview. Missing/unsupported libraries,
missing connected pads, or changed geometry of any pad whose net has routed
copper are conflicts (`footprint_replacement_unsafe` for rebuild/geometry
failures). Konnect does not move tracks to fit different pad locations. A
replacement with unchanged routed-pad geometry keeps its copper intact. With
unresolved copper, all pad geometry must stay unchanged, including pads without
assigned nets.

Routed pad-net changes can now proceed when every existing pad on the old net
maps to the same nonempty destination in the saved schematic. All tracks, arcs
and vias on that old net receive the new name, preserving their KIIDs and every
geometry field. `copper_changes` previews each KIID, kind, old name and new name.
Partial splits, skipped/board-only terminals, zones (whose nets KiCad 10 IPC
cannot expose), unnetted copper and ambiguous repeated pads remain conflicts.
This is net reassignment, not a routing or clearance check.

Plan revisions now cover raw live footprint/copper objects and prepared library
bytes. Moving copper under the same KIID or editing a library after preview
invalidates apply. `coverage.footprints_replaced` and `coverage.copper_reassigned`
are new planned/applied counters. Updated-footprint, reassigned-pad and new
completion counts use readback. A completed commit with verification differences
returns `applied_with_differences` and diagnostics; a verification failure returns
`mutation_outcome_uncertain`, requiring inspection of the open board before
retrying. Neither means that the board was rolled back or saved.

## Unreleased: verified routing batches and in-place edits (minor release)

Creation PR 12. New `route_batch(board, tracks?, vias?)` applies explicit copper
in one live KiCad undo commit. Each track entry has `net_name`, `layer`, optional
`width` and 2–201 `points: [{x,y}, ...]`; every adjacent pair becomes a segment.
Via entries take `net_name`, `x`, `y`, optional `drill` and `pad_size`. At least
one object is required; expanded segments plus vias are limited to 200. Every
entry is prepared before mutation. This tool does not plan a route or avoid
obstacles, and does not replace the documented Freerouting failure policy.

`route_trace`, `route_pad_to_pad` and `add_via` use the same verified creation
path. Nets must already exist on the live board and copper layers must be
enabled. Pad routing checks live reference/pad uniqueness, net membership and
layer coverage; it refuses repeated physical anchors rather than selecting the
first. The L-bend remains horizontal then vertical, without clearance proof.

Omitted widths now use the live effective netclass preferred width. Explicit
widths below it are refused by Konnect's `at_least_preferred_width` policy.
KiCad's preferred width is not itself a DRC minimum or current-capacity proof.
Via dimensions default to the live class drill/diameter. Missing live rules do
not fall back to saved project settings or guessed defaults. Copper dimensions
round to nearest nanometer before width/annulus checks. Coordinates are bounded
to ±2000 mm, dimensions to 1 nm–100 mm; via diameter must exceed drill after
rounding and zero-length segments refuse.

New `query_vias(board, net_name?, limit?, offset?)` reads live via KIIDs,
positions, net, pad-stack layer list and primary diameter/drill with the shared paging/byte
budget. `delete_via(board, uuid)` requires an observed unlocked via and proves
absence after deletion; a trace or stale KIID is not accepted.

`modify_trace` now requires only `board` and `uuid`, plus at least one of its
existing optional trace fields. It updates the observed straight trace in place,
preserving KIID, parent, lock and omitted values. Locked/unknown-state objects
refuse. No delete-and-recreate operation occurs.

Creation replies add `created`, `modified`, `deleted`, their verified counts,
readback KIIDs and rule-check evidence. Existing single-item geometry fields are
copied from readback; `source` is now `live_kicad_ipc`. A complete reply requires
matching receipts, object identity, net/geometry readback and inventory checks.
Commit/readback failures return `mutation_outcome_uncertain`; inspect the open
board before retrying, even if backend recovery may have run. These seven tools
adopt the shared outcome envelope (one request is one outcome unit; copper-item
counts remain separate). Protocol/schema rejections retain the framework error
contract; handler-level results carry the envelope. Preflight refusals are failed,
with no writes; uncertain
outcomes do not claim rollback. Query/deletion have no saved-file fallback.

No clearance/short/DRC pass, zone refill or save is implied. `delete_trace`,
differential-pair routing and Specctra import retain their existing contracts.

## Unreleased: initial custom DRC rule writer

Creation PR 13 is in progress. `create_custom_drc_rule` previews by default and
can create a named unconditional `clearance` or `track_width` minimum. Apply
requires `dry_run: false` and the exact `expected_plan_revision` returned by the
preview, including the saved board and project bytes. Names are limited to ASCII letters, digits, dot, hyphen and underscore;
minimums are 1 nm–100 mm in whole nanometers. Duplicate names are refused.

Existing `.kicad_dru` files must contain only version 1 and the writer's canonical
single-line unconditional minimum format. Other rule syntax, formatting and
comments are refused unchanged; this initial tool does not edit or delete rules.
It checks KiCad IPC ownership and the canonical board lock (including when
addressed through an alias), runs KiCad DRC on an isolated,
KiCad-authored fixture with a probe rule, and requires a reported violation from
that probe before writing. KiCad's exit code alone is not sufficient: an invalid
rule can be ignored while DRC exits successfully. Rule and project paths must be regular files or absent; symlinks and directories
are refused. The validated candidate is written with a revision check and read back. An uncertain write requires inspecting
the saved rule file before retrying. This validates the narrow rule syntax; it
also runs DRC on a private copy of the saved target board and project, with
candidate rules, and reports violation and unconnected-item counts. External
libraries are not copied, schematic parity is not requested and zones are not
refilled. Missing project files use a synthetic default project and are labelled.
The result is a snapshot, not a claim that the live board is clear.

`set_design_rules` and `get_design_rules` now support `min_copper_edge_clearance`,
`min_silk_clearance` and `min_via_annular_width` in millimeters. Project writes
reject duplicate JSON keys and linked or non-regular project files, check board
and root schematic locks, and use a conditional write with saved-byte readback.
A board alias resolves to its physical project's path when setting rules.

The verification toolset also provides `set_netclass_diff_pair` and
`delete_netclass` on saved project data. Both preview by default and require the
returned `expected_plan_revision` to apply. Deletion refuses Default, ambiguous
names and classes referenced by saved patterns or assignments; it does not
inspect schematic connectivity. These tools do not validate live netclasses.

The continuation in #38 adds general expressions, rule editing/deletion and
revision-bound DSN/SES handling within the explicit profile described above.

## Unreleased: render images and focused views (minor release)

Creation PR 4 (`docs/CREATION_HANDOFF.md`).

- **`render_schematic_png` with `inline: true`** now returns two MCP content
  blocks: JSON text with the existing path, actual dimensions and byte count,
  followed by an `image` block (`mimeType: "image/png"`). The `png_base64` JSON
  field is removed. Read the image block's `data` when consuming bytes; an
  image-capable client can display it directly. Without `inline`, the response
  remains JSON text and the PNG is still written to disk.
- **`compare_visual_baseline` with `inline_diff: true`** uses the same pair of
  blocks, preserving drift metrics and warnings and removing the
  `current_png_base64` JSON field. Despite the option's historical name, the
  image is the current full-sheet render, not a difference heatmap. Baseline
  capture, comparison width and drift thresholds are unchanged.
- **`render_schematic_png` accepts `region: {x, y, width, height}`**, in mm
  measured from the page's top-left. All four values are required; coordinates
  must be finite and nonnegative, dimensions finite and positive, and the
  rectangle must fit inside the exported page. `width_px` is the cropped image's
  width, so the region is rasterized directly at that resolution. Region output
  is bounded to 8192 pixels high and 16,777,216 pixels in total; reduce
  `width_px` or widen the region when refused. Crops require explicit mm page
  dimensions in the SVG, as KiCad exports them. Full-sheet rendering and stored
  baselines keep their existing rasterization path.
- **`get_board_2d_view` accepts `side: "top" | "bottom"`** (default `"top"`)
  and positive finite `zoom` (default `1.0`; larger values zoom in). Invalid
  values are refused before starting KiCad. It still returns one PNG image
  block, uses the saved board, and preserves the existing width/height defaults
  and 100–4000 pixel clamps. Its temporary PNG now lives in a private directory,
  so an existing neighbouring `<board>.render.png` is preserved. This is KiCad's
  orthographic 3D renderer; use `export_svg` for selected-layer 2D plots.

## Unreleased: board geometry: `query_board_region`, true outline containment (minor release)

Creation PR 7 (`docs/CREATION_HANDOFF.md`).

- **New tool `query_board_region`** (placement toolset, read-only). Name exactly one
  of `bbox`, `around` (`reference`, optional `pad`, `margin_mm`) or `point`
  (`x`, `y`, `radius_mm`); optional `kinds`, `layer`, `net`, `limit` (default 50, at
  most 200) and `board_source`. It returns the items in the area nearest first, with
  `total_matches`, `counts` and `truncated`.
- **`score_placement` judges containment against the true Edge.Cuts outline.** A
  rounded, notched, polygon or cut-out outline no longer gives `outline_unproven`; it
  gives `outline_shape: "closed"` and the checks run. `outline_unproven` now means the
  outline does not close or has an unreadable graphic. Each `outside_outline` hard
  failure adds `overhang_mm` and `relation`; the response adds `outline` and
  `edge_mount_listed`. A rectangular outline scores as before. A board that used to
  return `outline_unproven` can now return `pass` or `hard_fail`, so a caller that
  treated `outline_unproven` as the only reason to fall back to DRC should keep doing
  so for open outlines only.
- **`place_decoupling_caps`, `auto_place_from_schematic` and
  `refine_placement_force_directed` are unchanged**: they still refuse a non-rectangular
  outline. The score they report for such a board is now the truthful one, so
  `place_decoupling_caps`'s `verdict_after_plan` can read `hard_fail` where it read
  `outline_unproven`.
- **`audit_manufacturing`, `validate_for_manufacturing` and `run_design_review`** check
  the outline for real. They used to test for the string `Edge.Cuts`, which every KiCad 6+
  board holds in its layer table, so a board with no outline passed and no part could be
  found outside one. They now report a missing outline, an outline that does not close, and
  each footprint whose courtyard, pads or silkscreen field text cross or sit outside it,
  with the overhang in mm (`audit_manufacturing` and `validate_for_manufacturing` add an
  `outline` object). A pad over the edge or a part wholly outside is an error; a courtyard
  alone or estimated field text is a warning. The new argument `edge_mount_references`
  (exact references, or a prefix ending in `*`) lists parts that may sit on the edge on
  purpose; they are reported as `info`, and `validate_for_manufacturing` does not count
  them against `READY`. A board that passed these tools only because the check could not
  fire can now be `NOT READY`.
- **`query_traces`** takes `limit` (default 200, at most 1000) and `touching_pad`
  (`reference`, `pad`). Its response adds `total_matches` and `truncated`; `count` is now
  the number returned, so a board with more than 200 segments needs `limit` raised to get
  them all in one call.

## Unreleased: `update_pcb_from_schematic` copies symbol fields and can delete orphan footprints (minor release)

Creation PR 9 (`docs/CREATION_HANDOFF.md`). Two additions to the sync; both are
visible in the response, and the second is off unless asked for.

- **Fields are copied.** The sync used to copy only Reference, Value, the footprint
  ID, DNP and pad nets. It now also sets the footprint's Datasheet, Description and
  every user field to the symbol's value, as KiCad's Update PCB does. A user field
  the footprint lacks is created hidden on the fabrication layer at the footprint's
  origin; one the symbol leaves empty is not created. A footprint field the symbol
  does not have is left alone. **A board that was `noop` can now be `ready`** when a
  footprint's Datasheet or Description differs from the schematic's, so a dry run
  that used to report nothing may list field changes. Each `update` change gains
  `field_changes: [{name, from, to}]` (only the fields that differ), each `add` gains
  `fields`, and `coverage` gains `fields_updated: {planned, applied}`. `applied` is
  the number of fields the board read back with the symbol's value, and a field that
  did not land is a `field_readback_differs` diagnostic.
- **Orphans are listed always and deleted on request.** A board footprint tied to a
  symbol that is no longer in the saved schematic is listed under
  `orphan_footprints` (`kiid`, `reference`, `value`, `footprint_id`, `symbol_path`,
  `locked`, `outcome`, `attached_copper_count`, and the first 25 `attached_copper`
  items). Nothing is deleted by default. `delete_orphan_footprints: true` plans a
  `delete` change for each one and the apply deletes exactly those. Pass the same
  value to the dry run and the apply: the plan revision covers the deletions, so a
  plan reviewed without the flag cannot be applied with it. Never deleted: a locked
  footprint (`kept_locked`), a footprint with no schematic identity, a board-only
  footprint, and the footprint of a symbol that is only excluded from the BOM.
- **Copper on an orphan.** A track, arc or via on the same net as one of the orphan's
  pads, with an end inside the circle that holds the pad, counts as attached. With
  `delete_orphan_footprints` alone that makes the plan a `conflict`
  (`orphan_footprint_has_tracks`, outcome `refused_copper_attached`) that changes
  nothing and lists the copper. `delete_orphans_with_tracks: true` (valid only with
  `delete_orphan_footprints`, else `invalid_argument`) deletes the footprint and
  leaves the copper on the board.
- **Applied counts come from readback.** `coverage.orphans_deleted` is
  `{planned, applied}` and `deleted_footprints` lists the footprints the board no
  longer lists after the commit. A footprint KiCad still lists is an
  `orphan_footprint_still_present` diagnostic and is not counted. The deletions are
  in the same single undo entry as the rest of the apply.
- `board_only_preserved` no longer counts a footprint that is planned for deletion.

## Unreleased: `replace_component` swaps the instance's `Sim.*` fields (minor release)

`replace_component` now removes the replaced instance's `Sim.*` fields from every
placed unit and copies the new library symbol's, hidden, as a placement does. KiCad's
simulator reads the instance's fields only, so before this a diode replaced by a
resistor kept `Sim.Device=D` and simulated as a diode, and a part replaced into a
symbol with Sim fields got none.

Hand-edited `Sim.*` fields go with the old part. The result adds
`sim_fields_dropped` and `sim_fields_added`, each a list of `{name, value}` that
changed; restore a dropped value with `edit_schematic_component`. Replacing a symbol
with itself leaves the fields alone. The reference, Value and Footprint still are not
changed, so a replacement with no Sim fields of its own (such as `Device:R`) is
inferred from its reference prefix: rename `D1` to `R1` to simulate it as a resistor.

## Unreleased: long results are paged and capped in size (minor release)

Creation PR 3. The client refuses a tool result near 50,000 characters, and `run_erc`
and `run_drc` results of 51 to 71 thousand were refused in real use. The tools below
now stop at 40,000 characters of listed items, even before `limit`, and say so.

- **`run_erc`** gains `limit` (default 100, 1 to 10,000) and `offset`. It used to
  return every violation. `total`, `errors`, `warnings` and the new `by_rule`
  (`[{rule, severity, count}]`, most first) still count every violation; `shown`,
  `offset`, `limit`, `truncated`, and, when truncated, `next_offset`, `byte_capped`
  and `hint` describe the page. `output` still writes the full, unpaged response.
- **`run_drc`** keeps `limit` (default 50) and gains `offset`, `by_rule`, `next_offset`,
  `byte_capped` and `hint`. A `limit` that is not a whole number from 1 to 10,000 was
  silently replaced by 50; it is now refused with `invalid_argument`.
- **`get_drc_violations`** returned every violation. It now takes `limit` (default 50)
  and `offset` and returns the same paging fields as `run_drc`. A caller that read the
  whole list in one call must follow `next_offset` or pass `output`.
- **`list_schematic_components`** (`limit` 200), **`list_symbol_libraries`** and
  **`list_footprint_libraries`** (`limit` 100) take `limit` and `offset`. `count` is
  still the whole list. Their key (`components`, `libraries`) holds one page.
- **`load_toolset`** returns each tool's first sentence, at most 110 characters, instead
  of its whole description. Pass `detail: "full"` for the old text. `tools/list` is
  unchanged. An unknown `detail` is refused.

## Unreleased: Freerouting on boards with rounded outlines, rounded pads and pours (minor release)

Creation PR 2b. `export_specctra_dsn` used to refuse any board with an arc in its
outline (including the rounded outline `add_board_outline` draws), a rounded-rectangle
or oval pad, or a copper zone. It now exports them; the other refusals stand.

- **Outlines.** One closed loop of `gr_line`, `gr_arc`, `gr_rect`, `gr_circle` and
  `gr_poly` on `Edge.Cuts`. The DSN writer has no arc, so arcs and circles become
  chords whose middle strays at most 5 um from the true curve; the manifest says so.
  Bezier curves (`gr_curve`), arcs in the pre-KiCad-7 centre-and-angle form, two
  loops and loops enclosing no area are refused.
- **Pads.** `roundrect` is written as its bounding rectangle: the router never sees
  copper that is not there, and may not use the corners. `oval` is written as a
  stadium (a path as wide as the short side); an oval with equal sides is a circle.
  That release refused trapezoid and custom pads.
- **Zones.** A copper pour becomes a Specctra `plane` of its net on each of its copper
  layers, which is how KiCad's own DSN export writes one. A rule area that forbids
  tracks or vias becomes a keepout (tracks only, vias only, or both). Both come from the
  zone's outline, not its fill: thermal reliefs and clearance gaps are not modelled, so
  run DRC after a refill. A pour with no net, a pour on a net no pad is on, and a zone
  with more than one outline are refused. The manifest gains `zone_plane_count` and
  `zone_keepout_count`. The SES import adds tracks and vias only and refuses a board or
  manifest whose zone inventory differs from the export's; it never edits a zone.
- **Native bridge.** With `native_bridge_mode` `prefer`, KiCad's own DSN for a board with
  rounded pads is no longer adopted (KiCad writes them as polygons, which the differential
  check does not model), and the Rust DSN is used. `require` refuses.
- **Freerouting setup.** `check_freerouting` reads the Java version the JAR needs from the
  JAR itself and looks for a Java that meets it (`java_path`, `JAVA_HOME`, `PATH`, the
  usual JDK folders). It returns `setup` with the exact steps when the JAR or the Java is
  missing, and `available` is now false when the JAR cannot be started (it was true
  whenever any Java started). `route_specctra_dsn` takes `java_path` and refuses before
  starting anything when no Java meets the requirement. Konnect downloads and installs
  nothing: that is your decision, and the steps are the commands you would run.

## Unreleased: wiring tools report the nets they join, and stubs and wires stop joining others (patch release)

Creation PR 2 (`docs/CREATION_HANDOFF.md`), on top of the route check above.

- **Stubs (#899).** `connect_to_net` and `batch_connect_to_net` with a `stub_length`
  above zero now check the stub the way a route is checked. With `direction` `auto`
  they take the pin's outward direction first and then each other direction, and keep
  the first whose wire joins nothing but the pin's own net. A named `direction` that
  would join is refused by `connect_to_net` with `plan_blocked` (one reason per
  direction tried) and skipped by `batch_connect_to_net`, which adds
  `"<ref>.<pin>: <reason>"` to `errors`. Reaching something already named by the
  stub's own net is not a join, whichever name that net carries (a power symbol's
  name outranks a local label's, and the label still names it). The chosen
  `direction` can differ from before when the outward one was blocked.
- **Labels with no stub.** A label attaches to any wire it lies on, so `stub_length` 0
  is checked too: a pin that sits mid-span on a wire with no junction would join that
  wire's net through the label. `connect_to_net` refuses it with `plan_blocked`;
  `batch_connect_to_net`, including its default label-only mode, skips the pin into
  `errors`. A negative `stub_length` is refused with `invalid_argument`.
- **A pin is not a tap.** `connect_pins`, `batch_connect_pins`, `connect_to_net` and
  `batch_connect_to_net` (with or without a stub) no longer allow the net of a wire a
  pin lies on without a junction: the route's, stub's or label's own T would join it,
  so they refuse (the batch tools skip the pin into `errors`). `connect_to_net` with
  `pin_x`/`pin_y` that are a placed pin's end counts as that pin. Any other
  coordinate (`add_schematic_connection`, `connect_to_net` at a free point) still taps
  the wire it lies on, as asked. `connect_pins_to_bus` checks each stub, bus entry
  and label the same way and skips a pin that would join a foreign net into `errors`.
- **Unreadable symbols.** The stub and route checks need every placed symbol's
  library pins. When one cannot be read, `connect_pins`, `add_schematic_connection`
  and `connect_to_net` refuse with `plan_blocked` and a reason that begins "cannot
  check what the ... would join", because the check could not run; no join was found.
  `batch_connect_pins`, and `batch_connect_to_net` with a stub, skip each pin into
  `errors` with the same reason. A label with no stub is still judged, on the one
  thing it can join, a wire under it: it goes on unless that wire is another net,
  does not already carry the name, and the point is not a free coordinate.
- **Failed batches.** `batch_connect_to_net` sets `isError` when every pin was
  skipped, as `batch_connect_pins` does. A direct call with a negative `stub_length`
  is refused there too.
- **Junction dots (#900).** `add_wire`, `batch_add_wire` and the stub wires dot only
  the T-junctions the new wire forms, not every dot-less T on the sheet. A sheet that
  had one used to gain a junction, and so a joined net, on any wire drawn anywhere.
- **`nets_joined`.** `add_wire`, `batch_add_wire`, `connect_pins`,
  `batch_connect_pins`, `add_schematic_connection`, `connect_to_net` and
  `batch_connect_to_net` add `nets_joined`: a list of `{"nets": [...]}`, one entry per
  net that now holds two or more nets the sheet had before, named by label or, when
  nothing names a net, as `unnamed net with R1 pin 2`. It is `[]` when nothing was
  merged and `null` when a placed symbol's pins cannot be resolved. A net of bare
  wires is not listed. `batch_connect_to_net` reports it in every mode, the default
  label-only one included, where two labels of one name merge their nets. `add_wire` and `batch_add_wire` take coordinates, so they draw
  what they are given and only report. Check the result against intent with
  `compare_netlist`.

## Unreleased: routed connections refuse to join another net (patch release)

`connect_pins`, `batch_connect_pins` and `add_schematic_connection` route an
L-bend, horizontal leg first. A leg that passed over another pin's tip got a
junction there, and a corner that landed on a sheet pin connected to it. Each
route also dotted every junction-less T anywhere on the sheet, which KiCad
reads as two nets. So pins, labels and sheet pins on other nets (or on none)
silently joined, and the call still reported success (#887).

Each route now dots only the T's it forms itself, and is checked before it is
written. If the horizontal-first bend would join anything beyond the nets at
its two endpoints, the vertical-first bend is tried. Ending on a wire mid-span
still taps that wire's net. If both bends would join another net, or a placed
symbol's pins cannot be resolved so the check cannot see them,
`connect_pins` and `add_schematic_connection` refuse with `plan_blocked` and
write nothing. `reasons` holds one entry per bend tried.
`batch_connect_pins` skips that pair, adds
`"<ref1>.<pin1> -> <ref2>.<pin2>: <reasons joined by '; '>"` to `errors`,
still writes the other pairs, and counts only routed pairs in
`connected_count`.

Because the corner can now be on either side, `connect_pins` and
`add_schematic_connection` add `path`: the route's points as `[[x, y], …]`,
corner included. A route that merely crosses another wire without a junction
is not a connection and is unchanged.

## Unreleased: omitted rectangular symbol pin coordinates are distributed (patch release)

`create_symbol` no longer places every coordinate-less rectangular-unit pin at
one point. On each angle-selected edge (left by default), omitted `y` values
for left/right pins or omitted `x` values for top/bottom pins are spaced at
2.54 mm pitch in input order. Supplied edge-axis coordinates are preserved and
automatic slots avoid them. Repeated physical pin numbers share an automatic
slot on the same edge, preserving intentional graphical stacks.

This shared rectangle behavior applies to `pins`, `units[].pins`, and a glyph
that falls back to a rectangle. Existing body sizing can still move the other
coordinate outward to meet the body; use the returned resolved pin coordinates
for wiring. Custom `graphics` still require explicit coordinates and glyphs
that fit retain their established layout. Tool schemas and response shapes are
unchanged; this does not infer electrical pin roles or redesign a supplied layout.

## Unreleased: project-file writers refuse while KiCad holds the board (patch release)

`set_design_rules`, `create_netclass` and `assign_net_to_class` edit the
board's sibling `.kicad_pro`. When KiCad saves a board it holds, it rewrites
that file from its own copy. So an edit made while KiCad held the board was
reported as a success and then reverted on KiCad's next save, with no warning.
On KiCad 10.0.5, all three values went back as soon as `run_drc` with
`sync_live_board` saved the board.

All three tools now run the check `set_predefined_sizes` already runs. While
KiCad holds the board, they refuse and leave the project file untouched. The
check comes before the file is read as well as before it is written, so a call
that would change nothing is refused too: while KiCad holds the board, the file
can be older than what KiCad holds. Close the board in KiCad, or make the
change there, and retry. A KiCad that holds a different board, or none, does
not affect these tools. Response shapes are unchanged (#791).

## Unreleased: `get_board_extents` names what KiCad will not list, and measures text boxes (minor release)

KiCad 10 will not list tables or generators through `GetItems`; it answers
`AS_BAD_REQUEST`. The live read used to skip both without a word, so an answer
read as complete bounds when it was not. It now asks for both on every read and
adds `unavailable_item_classes`, one entry per class it could not measure:

- `{"class": "tables", "reason": "refused", "kiapi_status": "AS_BAD_REQUEST",
  "message": "…"}` carries KiCad's own answer;
- `{"class": …, "reason": "undecodable", "listed_count": n}` is for a KiCad that
  does list a class the bundled protocol has no message for, so the items
  cannot be measured.

A class that Konnect does measure, if KiCad refuses it the same way, is now
named there too, and the rest of the read still answers. It used to fail the
whole read. Any other failure still fails the read. A saved-file answer
carries `unavailable_item_classes: []`, since it lists every item and names
what it cannot measure in `unmeasured_item_counts`.

The saved file now measures text boxes, as KiCad does: their corners, or the
four `pts` KiCad writes for a turned box, plus half the stroke width whether or
not the border is drawn. Text overflowing the box does not count. Board text
boxes move from `unmeasured_item_counts` to `measured_item_counts`
(`text_boxes`). Footprint text boxes count toward their footprint's box, except
on `Cmts.User`, `Dwgs.User`, `Eco1.User`, `Eco2.User` or a private layer, and
`footprint_text_boxes` is gone from `unmeasured_item_counts`. A saved-file
extent can therefore grow where a board has text boxes.

A footprint point or a via layer whose `size` is present but unreadable is now
skipped and counted in `skipped_item_count`. The point used to take the 1 mm
default, and the via used to keep its base diameter (#688).

## Unreleased: `update_pcb_from_schematic` places footprints with their library data (patch release)

Footprints that `update_pcb_from_schematic` added used to reach the board with
only their pads, drawings and Reference/Value fields. Everything else the library
footprint carries was left at its default:

- the mounting style (`smd`, `through_hole`) and exclusion flags from `(attr …)`;
- the description and keywords;
- every 3D model.

As a result, KiCad treated each synced part as unspecified. `export_3d` with its
default arguments left all of them out of the STEP, and KiCad's DRC flagged each
one as `lib_footprint_mismatch`.

A footprint the sync adds now carries all of these from its library. DNP still
comes from the schematic, overriding a library `dnp`, as in KiCad's own Update
PCB from Schematic.

The post-apply readback also checks each footprint's instance attributes and 3D
model files against what was sent. The attributes are the mounting style,
`board_only`, `exclude_from_pos_files`, `exclude_from_bom`,
`allow_missing_courtyard`, `allow_soldermask_bridges` and `dnp` (DNP as finally
sent, after the schematic's override). A difference is reported in `diagnostics`
as `board_readback_differs`, the same way a changed drawing count is reported.

`update_footprints_from_library` uses the same readers, so it now accepts a 3D
model hidden with KiCad 10's `(hide yes)`. 16 models in KiCad 10.0.5's own
library are written that way, and the refresh used to refuse those footprints.
Both tools now refuse a model whose `(opacity …)` is present but not a number,
where it used to be read as fully opaque. An absent opacity still defaults to
fully opaque.

Library properties (Datasheet, Description and custom fields) and each field's
layer and visibility are not part of this change (#789).

## Unreleased: grid-snapped coordinates are written as KiCad writes them (patch release)

A point snapped to the 1.27 mm grid is now rounded to the six decimals KiCad
writes. `bulk_move_schematic_components` used to write a symbol at
132 × 1.27 as `(at … 167.64000000000001 …)` and report the same value as
`placements[].new_y`. It now writes and reports `167.64`, and `add_wire`'s
`added_wire` echo is rounded the same way. The values differ by less than
1e-12 mm; nothing else in the request or response changes (#744).

## Unreleased: `open_schematic_viewer` reports a viewer that exits during startup (patch release)

`open_schematic_viewer` used to return `launched: true` as soon as the viewer
process spawned, even when it crashed straight away, for example on Linux with
no `DISPLAY` or `WAYLAND_DISPLAY`. It now watches the viewer for one second. If
the viewer exits in that time, the call is an error whose message gives the exit
status and the last 20 lines of the viewer's stderr, each cut to 500
characters. A viewer that is still running after that second gets the same
successful response as before. Every successful call now takes about one second
longer, and on the stdio transport no other request is answered during it.

The viewer no longer inherits the server's stdin and stdout, which carry the
stdio transport's JSON-RPC stream. Its stderr is read by the server and written
to the server log as `schematic_viewer` warnings, so that output now stops when
the server exits (#702).

## Unreleased: `get_board_extents` reads the live board and measures every item (minor release)

`get_board_extents` used to ask KiCad for the box of an empty item list.
KiCad 10.0.5 answers that with no boxes on every board, so the IPC branch never
answered. The tool then discarded the failure and answered from the saved file,
using only top-level `gr_line` endpoints and footprint anchor points (#688).

It now lists each class of board item and has KiCad measure every one in
`BBM_ITEM_ONLY` mode, which leaves footprint text out. It reads through the same
board-source contract as `get_layer_list`:

- **New argument:** an optional `board_source` (`auto`, `live`, `saved`). The
  default, `auto`, answers from KiCad when it holds the board.
- **When KiCad holds the board but cannot complete the read,** the call is
  refused rather than answered from a file that may be older than the editor.
- **The saved file is measured the way KiCad measures a live board:** pads,
  graphics with stroke width, tracks and arcs with width, vias and zone outlines.
  It agrees with KiCad item by item on its demo boards.
- **What the file cannot be measured for, it names:** board text, dimensions,
  text boxes, targets and the like are counted in `unmeasured_item_counts`.

Response changes:

- **New fields:**
  - `item_count`;
  - `measured_item_counts` and `unmeasured_item_counts`, objects keyed by item class;
  - `skipped_item_count` (unreadable items in the saved file);
  - `shared_kiid_count` (items KiCad listed under a KIID it had already listed);
  - `sources` (`{"bounds": "ipc"}` or `{"bounds": "saved_board"}`);
  - `source_evidence`.
- **`source`** still reads `ipc` or `file`.
- **A board with no items** now returns `null` for `x_min`, `y_min`, `x_max`,
  `y_max`, `width` and `height`, with `item_count: 0`. It used to return a zero
  box with `source: "empty"`.
- **Values change:** a saved-file answer now includes pads, tracks, vias, zones
  and stroke widths, so it is usually larger than before; a live answer is
  KiCad's own measurement.

`update_pcb_from_schematic` measures the live board the same way, and stages new
footprints 5 mm to the right of it. It used to stage them beside the page origin
(0, 0), because it read KiCad's empty answer as an empty board. Staged positions,
and therefore `plan_revision`, differ from plans computed before this change.
Apply already requires a fresh dry run.

`update_pcb_from_schematic` stages the footprints it adds beside the same live
measurement, and now says what that measurement covered. Its dry-run and apply
responses gain `staging`:

- `basis` is one of:
  - `complete_geometry`: every class was listed and measured;
  - `partial_geometry`: staged beside what KiCad measured, without the classes
    listed below (on KiCad 10.0.5, every board's tables and generators);
  - `empty_board`: every class was listed and none held an item;
  - `no_measured_geometry`: nothing was measured, but some classes could not
    be listed, so the board is not known to be empty. Staging starts at the
    origin.
- `unavailable_item_classes` uses the same shape as `get_board_extents`.

`staging` is `null` when the sync was refused before it read the board. It
never refuses a sync: staging is a starting position.

## Unreleased: `check_freerouting` reports where it searched (minor release)

The `jar_path` argument of `check_freerouting` and `route_specctra_dsn` was
described as "uses config default", but no Freerouting setting exists. Both
descriptions now list where discovery looks, in order: the directories named
by `KICAD10_3RD_PARTY`, `KICAD9_3RD_PARTY` and `KICAD8_3RD_PARTY`; the KiCad
10.0, 9.0 and 8.0 plugin folders `$HOME/Documents/KiCad/<version>/3rdparty/plugins`,
`$HOME/.local/share/kicad/<version>/3rdparty/plugins` and, on Windows,
`$USERPROFILE/Documents/KiCad/<version>/3rdparty/plugins`; `freerouting.jar` in
the server's working directory; `/usr/local/lib/freerouting` and
`/opt/freerouting`; then every directory on `PATH`. The search and both
descriptions are built from the same table of places, and the search itself is
unchanged.

When nothing is found, `check_freerouting` adds `searched_locations`: one
entry per location visited, with `kind`, `location_path`, `max_depth` and
`exists`, read from the server's own environment. `location_path` is always
absolute: a relative value from the environment is reported against the
server's working directory, where the search reads it. A location reached twice, such as the
`Documents` plugin folders when `HOME` and `USERPROFILE` are the same
directory, is searched once. When `jar_path` is passed and is not a file, it
reports `checked_path` and says so instead of giving download advice.
`route_specctra_dsn` now refuses such a `jar_path` with `file_not_found` naming
the path, where it used to answer "install Freerouting or pass jar_path"
(#787).

## Unreleased: `suggest_jlcpcb_alternatives` matches KiCad footprints and ranks by library type (minor release)

`suggest_jlcpcb_alternatives` used the last `_` segment of the footprint ID as
the package, so every standard KiCad footprint (`C_0402_1005Metric` becomes
`1005Metric`) matched nothing and returned `[]`. It now maps the footprint to
the package names LCSC uses: two-terminal chip parts to their imperial size
(`0402`), named discrete packages through a measured alias table (`SOT-23`,
`SOT-223`, `SOD-123`, `SMA` and others), and SOIC, SOP, TSSOP, MSOP, SSOP,
quad flat and leadless ICs by pin count and body size. Packages are compared
exactly, so `0402` no longer also matches `0402x4` arrays. A value without a
library prefix is still taken as LCSC's own package name, so `footprint: "0402"`
keeps working. A library footprint with no known LCSC package is refused with
`invalid_argument` on `footprint`, where it used to return an empty list.

The value now matches as a whole value in the description or the
manufacturer part number: no digit or `.` may come directly before or after
it. `10k` used to match `110kΩ` and `510kΩ`, and `20pF` matched `220pF`. Unit
spellings are not converted; `100nF` does not find `0.1uF`. An empty value is
refused.

Results used to be ordered by price alone. Parts with fewer than `min_stock_count`
units in stock (new, default 100) are now excluded. The rest are ranked Basic,
then Preferred, then Extended when `prefer_basic` (new, default true) is on,
then known price before unknown, price ascending, stock descending and LCSC
number. A stored price of 0 is treated as unknown (#582): it sorts after every
known price, and `max_price_usd` excludes it. The response adds
`package_match` (the rule and the LCSC names searched), `value_match`,
`ranking` (the criteria and the effective settings), `count`, `matched_count`
and `exclusions`, which counts the parts the stock floor and the price limit
removed (#785).

## Unreleased: `konnect init` refreshes stale Claude hook matchers (patch release)

A hook's `matcher` is built from the tool registry, so it changes when a board
tool is added, renamed or reclassified. `konnect init` used to skip any hook
whose command was already in `~/.claude/settings.json`, leaving an older
install matching the old tool set. It now rewrites the matcher of an entry that
holds only Konnect's handler. When a user handler shares that entry, Konnect's
handler moves to a new entry with the current matcher, and the user's handler
keeps its own. An install whose matcher is already current is not rewritten.
Extra copies of Konnect's handler, such as a hand edit can leave, are removed
so that each hook runs once.
The `Hooks: N entries patched` count now includes refreshed entries and a
removed legacy handler, so it is non-zero whenever the hook settings changed
(#739).

## Unreleased: `create_schematic` and `set_schematic_page` move to `sch_hierarchy` (minor release)

`create_schematic` and `set_schematic_page` move from the `sch_components`
toolset to `sch_hierarchy`. Both act on a whole sheet file rather than on a
symbol: one creates the file, the other sets its paper size and orientation.
Their names, arguments and responses are unchanged.

A client that loads only `sch_components` and then calls either tool now gets
`toolset_not_loaded` naming `sch_hierarchy`; load that toolset as well. With
`auto_load_toolsets` enabled the call loads it automatically, as before.

`sch_components` drops to 18 tools and `sch_hierarchy` rises to 14. The two
freed slots leave room under the 20-tool toolset cap for a symbol-mirroring
tool (#450).

## Unreleased: autonomous placement apply retired and decoupling evidence narrowed (#754)

`auto_place_from_schematic` is now a deprecated diagnostic planner only. Its
default dry-run still returns the deterministic proposed layout and placement
scores, with `applied: false`, `plan_status: "blocked"`, and a reason explaining
that autonomous whole-board mutation is retired. Passing `dry_run: false`
returns structured `plan_blocked` before any board write. Callers should make
small, explicit `move_component` operations, read the requested board back
after each batch, and run placement scoring and DRC before continuing.

`score_placement` no longer treats a shared ground rail as proof that a
capacitor decouples the nearest IC. A decoupling-distance deduction now requires
the capacitor and IC to share a non-ground net used by no more than eight
distinct references. The response adds `decoupling_associations`, which names
the qualifying net and its fanout, and `unproven_decoupling_caps`, which explains
why no conservative association was made. The existing `uncoupled_caps` field
is retained for compatibility. Scores can therefore increase on boards whose
previous apparent cap-to-IC pairing was supported only by a board-wide rail.

The deprecated `refine_placement_force_directed` planner continues to block
non-improving plans, including score ties. Use explicit moves when a
score-neutral change is justified by design intent rather than weakening this
safety gate.

## Unreleased: bounded schematic-transfer create groups (#658, terminal increment)

`update_pcb_from_schematic` now sends creates in ordered groups of at most 32
footprints. All groups and updates remain inside one recovery-enabled KiCad
commit: successful publication produces one Undo entry. Applied counts are
reported only after the whole transaction publishes. The first rejected,
malformed or late response stops the apply; there is no automatic group retry
or partial publication. Known failures drop the transaction; bounded late-reply
recovery and unknown-outcome reporting remain as described below.

This is an item-count bound, not a request-byte bound or a guarantee against
KiCad listener limits/timeouts. There is no new input, general timeout setting,
automatic publish-on-readback, or change to other creation tools.

Live acceptance on KiCad 10.0.6 / Windows created 70 real-footprint instances
in 32/32/6 groups, observed all references, and verified one native Undo restored
the entire pre-apply serialized board. Redo restored the entire published state;
a final Undo left the disposable board unchanged. The ignored regression is
`sync_chunk_live_one_undo_restores_entire_board`; run it only with a disposable
sole open board identified by `KONNECT_LIVE_CHUNK_BOARD`. Its native action names
are version-specific test probes, not a new production API.

## Unreleased: unknown IPC outcomes (#658, first increment)

A delivered IPC request whose receive fails, whose envelope cannot be decoded,
or whose status is missing is no longer reported as a KiCad rejection. A failed
transaction rollback also makes the outcome unknown and preserves the original
error. Shared live-board reads/writes return an error with
`error.kind: ipc_outcome_unknown`, `error.board_state: unknown`,
`error.retry_safe: false`, and `error.reason`. `update_pcb_from_schematic`
preserves this error instead of converting it to a preflight `conflict`.

Do not retry a mutation or edit the saved file on this result. Inspect and
reconcile the requested live board first: some or all of the mutation may have
been applied. Konnect does not send a blind transaction drop after an uncertain
operation or publish. The diagnostic includes the known commit identifier, but
does not claim a successful rollback. Known API refusals retain their existing
classification and ordinary failed batches still attempt a drop.

The second increment opts only `update_pcb_from_schematic` into bounded
late-reply recovery. It captures the serialized live target before beginning
the transaction. One receive remains alive for the ordinary 30-second window
plus a 30-second recovery allowance; NNG cancels the request if the receive
itself times out, so Konnect does not cancel at the ordinary boundary or resend
the request. A reply arriving after the ordinary window aborts the apply.
The remaining recovery allowance is shared by exact-target checks, dropping
the known commit, and observing a fresh serialized snapshot. Confirmed drop
plus a byte-identical snapshot of the same document returns an **error**, not
success: `error.kind: ipc_batch_recovered`, `board_state: unchanged`,
`drop_confirmed: true`, `retry_safe: false`, and `reason`.

No reply, malformed envelope, failed drop, changed target, unequal snapshot,
or exhausted recovery budget remains `ipc_outcome_unknown`. A late publish
reply never triggers an automatic drop. Request-timer resends are disabled
on this scoped client; NNG peer-disconnect retransmission is not an exactly-once
guarantee. Neither outcome authorizes automatic retry or saved-file fallback.
Other tools keep their existing timeout. No new tool or timeout setting is
introduced. Chunking and its live one-step-undo evidence remain tracked in
#658, which this partial increment does not close.

## Unreleased: sheet-pin geometry findings

`validate_sheet_pins` keeps its read-only `issue_count` / `issues` response,
and now counts stored sheet pins whose position disagrees with their
rotation-selected edge or lies past its corner. New geometry entries have
`kind: pin_position_mismatch` (or `invalid_pin_rotation` when no edge is
identified), `schematic`, `sheet`, `file`, `pin`, `stored_position`,
`expected_edge`, `error`, and `recovery`. An expected edge names its side,
fixed axis/coordinate and the other axis's finite span. An invalid rotation
has no expected edge. Existing label-name and missing-child findings remain.

Inspect these findings before loading/resaving in KiCad: KiCad may relocate
an inconsistent pin onto another pin and join their nets without an ERC
warning. Correct the intended side/position explicitly with `edit_sheet_pin`
and verify the netlist. The validator does not modify either schematic, and
the existing add/edit behavior when `side` is omitted is unchanged (#687).
## Unreleased: reading the board's physical stackup (minor release)

The `pcb_board` toolset adds `get_board_stackup`. It reads the physical
stackup of the board KiCad holds open through `GetBoardStackup`: each layer's
type, thickness and material, dielectric εr and loss tangent, the copper
finish, impedance control, edge settings, and the board thickness KiCad
computes from the stack.

`findings` lists fabrication values the board leaves unspecified and, when the
optional `expected` stackup is given, every value that differs from it. The
tool is read-only and requires the requested board to be open in KiCad; it
never reads the board file in its place. KiCad 10 declares
`UpdateBoardStackup` but does not implement it, so changes are made in Board
Setup (#716). This is an additive tool and response surface planned for the
next minor release.

## Unreleased: installed guidance drift is reported (minor release)

`get_installation_info` adds a `guidance` object (#728). From the standalone
binary it holds `probe_status: "ok"`, `bundle_version`, and one entry each for
`claude` and `codex`: a `state` (`not_installed`, `current`, `out_of_sync`),
the install `marker` (`path`, `version`, `legacy`) or `null`, and per-item
`files` and `hooks` whose `status` is `current`, `different`, `missing`, or
`unreadable`. A `different` hook adds a `reason`: `legacy_handler` or
`other_executable`. `marker.version` is `null` when the marker is not a plain
version string. A client with no marker and no installed file is
`not_installed` even if hooks remain, since `uninstall` removes only the hooks
of the binary that runs it. An embedded or library server reports
`probe_status: "not_available"`.

The server checks each client once per installed guidance version, identified
by the install marker alone. A new binary over the same marker does not
rescan. The first start for a marker scans and records the
state in `~/.konnect/.guidance-checked-claude` or `.guidance-checked-codex`.
`konnect init` and `konnect uninstall` delete that client's record, so a
re-init with the same version is checked again.
Each client entry carries `checked`: `now` when this process scanned, or
`earlier` when it reuses the record. An `earlier` entry has `state` and
`marker` but no `files` or `hooks`.

The `initialize` result gains `instructions`, present only on the first
`initialize` after a scan that found a client `out_of_sync`. It holds one line
per such client, naming the marker version and the `konnect init` command to
run. Later starts with the same install marker omit it.

`konnect status` prints `[current]`, `[different]`, `[missing]`, or
`[unreadable]` for each skill file, agent, and hook in place of `[+]`/`[-]`,
and a closing `Guidance:` state line.

Nothing is installed or rewritten; the only files written are the two
records. A differing file is not classified as stale
or user-modified, because the version-only marker cannot tell them apart.

## Unreleased: opt-in custom fields in `batch_edit_schematic_components` (minor release)

`batch_edit_schematic_components` adds an optional `create_missing` boolean,
defaulting to `false`. Existing calls remain update-only. When it is `true`, a
missing custom field from an edit's `fields` object is created on every placed
unit of that component; a field already present on some units is updated there
and created on the remaining units in the same atomic file write.

Built-in properties remain update-only, and `Reference` cannot be routed
through `fields`. Custom field values must be strings. Duplicate assignments to
the same component and field are skipped after the first and reported in
`errors`, preserving the tool's existing partial-batch response contract.

Each successful field result adds `updated_units` and `created_units`; each
component result adds `updated_fields` and `created_fields`; the top-level
response adds `updated_unit_copies` and `created_unit_copies`. The existing
`updated_count`, `updated`, and `errors` fields keep their meanings.

## Unreleased: placed-footprint 3D-model editing (minor release)

The `pcb_components` toolset adds `set_placed_footprint_models`. It can inspect
the ordered 3D-model entries on one exact placed footprint, then append,
replace, or remove one zero-based entry. Every mutation requires the exact
`models_revision` returned by a current inspection and updates the complete
parent footprint through live KiCad IPC in one undo step.

Each model carries its path, offset, rotation, scale, visibility, and opacity.
Success is derived from a fresh readback; a changed precondition is refused as
`stale_target`, and an unconfirmed post-mutation state is reported as
`mutation_outcome_uncertain`. The tool requires the requested board to be open
in KiCad and never rewrites the board file behind the editor. This is an
additive tool and response surface planned for the next minor release.

## Unreleased: `route_pad_to_pad` reads its pads from the live board (patch release)

`route_pad_to_pad` wrote its tracks to the board open in KiCad but read the two
pad positions from the saved `.kicad_pcb`. After any unsaved move, including
one made by `move_component`, the track ended where the pad had been and the
call still reported `routed: true` (#700).

Both pads are now read from the board open in KiCad, the same lookup
`get_component_pads` makes first. The response adds `source: "ipc"`, and
`from` / `to` carry the live coordinates the tracks were drawn between. The two
segments of an L-bend are sent in one `CreateItems` rather than two. Arguments
are unchanged.

A footprint that is in the saved file but not on the live board is refused
with `Footprint 'X' not found on the board open in KiCad`, and a missing pad
with `Pad 'N' not found on 'X'`. Both are tool errors, and no track is written.
Before, the first case routed to the saved position, and a pad missing from
the file failed as an unclassified error rather than a tool result.

## Unreleased: `side` on the sheet-pin tools (minor release)

`add_sheet_pin`, `edit_sheet_pin`, and `import_sheet_pins` take one optional
`side`: `right`, `left`, `top`, or `bottom`, written as the KiCad rotations
`0`, `180`, `90`, and `270`. KiCad reads a sheet pin's edge from that rotation,
so `top` and `bottom` were unreachable: `add_sheet_pin` and `edit_sheet_pin`
had no rotation input at all and always wrote `0`, and `import_sheet_pins.side`
accepted only `right` and `left`.

Omitting `side` keeps the existing behavior exactly — the pin is written at
rotation `0`, on the right edge, and its position is not checked. **No existing
call changes meaning**, and nothing a caller could do before is refused now.

Supplying `side` also selects validation. The position is checked against the
named edge on both axes — the coordinate the edge pins the pin to, and the span
it runs along, corners inclusive — and a point that is not on it is refused with
`invalid_argument` naming the offending axis, before anything is written. Such a
point was previously written and then relocated by KiCad on load, so a caller
that starts passing `side` can see a refusal where it used to see a success
whose file did not describe the pin the editor showed. Surfacing that is what
the argument is for; omit `side` to keep the old behavior.

`import_sheet_pins` stacks a `top` or `bottom` import along the edge in x, as a
`right` or `left` import stacks down it in y, and continues after the pin that
reaches furthest along the edge it was given rather than after every pin on the
sheet or after a count of them — an edge holding pins in slots 1 and 3 is filled
through slot 3, so the import takes slot 4 and the gap at slot 2 is left alone.

**This can refuse an import that previously succeeded.** A single pin sitting on
an edge's last slot fills it through that slot while every slot before it stays
empty; the import continues after the furthest pin rather than filling the gap,
so it now returns an error where it used to place pins into the free space. The
refusal says how many slots below the outlying pin are empty and names moving or
deleting that pin as the remedy, rather than sending the caller to `edit_sheet`.
An imported pin is never written onto a coordinate something already stands on.
The stack still continues after the furthest pin genuinely on the edge rather
than filling gaps below it, but any slot already occupied is stepped over — by a
pin the rotation cannot attribute to an edge, by one `edit_sheet` stranded past
the end when it shrank the sheet, and by the corner KiCad would clamp such a pin
back onto. A count of those pins is not enough: it says how many to step past,
not where they are, so an import of several labels used to walk onto them.

Edge capacity is measured with the same slack the slot arithmetic uses. A span
that is an exact number of slots long does not divide to an exact integer once
it has been through a subtraction, so an edge could be judged one slot shorter
than it is — which decided whether a pin counted as being on the edge at all,
and so whether an import could overwrite it. It
derives every position itself, so it validates every one of them against that
edge before it writes any: an import that would run past a corner is refused
entire, with nothing written, rather than letting KiCad clamp the overflow onto
the corner. A sheet whose labels no longer fit on one edge therefore returns an
error where it previously returned success over a silently relocated pin.

Response `x`, `y`, and `side` are derived from the sheet pin read back out of
the committed file rather than echoed from the request; `import_sheet_pins`
reads `side` off a pin it actually saved and reports `null` when it saved none.

`edit_sheet_pin` gains `changed` and `requested_fields` next to the existing
`changed_fields`, matching `edit_sheet`. `changed_fields` now carries `side`
only when the rotation actually differs, so restating the edge a pin is already
on is reported as the no-op it is and commits nothing. The other fields keep the
behavior they had. Existing response fields keep their names and their meanings.

No tool, argument, or existing response field was renamed or removed. This
additive schema and response change is planned for the next minor release.

## Unreleased: `batch_connect_to_net` takes `connect_to_net`'s placement options (minor release)

`batch_connect_to_net` could only put a local label on each pin endpoint.
`connect_to_net` draws a wire stub, lets the caller choose its direction and
can place a global label, so a sheet built with the batch tool looked
different from one built pin by pin (#701).

The batch tool now takes `stub_length`, `direction` and `label_type`. Each one
applies to every pin in the call, and an explicit value places exactly what
`connect_to_net` places with the same value. The defaults keep the old output:
`stub_length: 0` (label on the endpoint, no wire), `direction: "auto"` and
`label_type: "net_label"`. `stub_length` must be `0` or more. Unlike
`connect_to_net`, `0` draws no wire at all rather than a zero-length one.

Each pin gets its own stub wire. Where a label of the net already sits at a
stub's end, from the file or from an earlier pin in the call, the batch reuses
that label instead of stacking a second one. An entry is `deduplicated` only
when the pin's wire and label both already exist.

`net` is accepted as an alias of `net_name`. Giving both with different values
is refused with `invalid_argument` on `net`, and nothing is written. Giving
neither is `invalid_argument` on `net_name`, as before.

A call that uses the defaults gets the same response as before. When any
option differs from its default, each `added` entry also reports `direction`,
`label` (`x`, `y`, `rotation`) and, for a drawn stub, `wire`. The top level
then also reports `stub_length` and `label_type`.

## Unreleased: `reload_server` and `get_installation_info` follow a replaced binary on Linux (patch release)

On Linux, once an update replaced the file at the serving binary's path,
`/proc/self/exe` gained a ` (deleted)` suffix. Both tools used that path
literally: `reload_server` failed with "could not open the Konnect binary at
… (deleted)", and `get_installation_info` reported
`binary_on_disk.probe_status: "launch_failed"` (#699).

When that suffixed path does not exist, both now use it without the suffix,
which is the installed path holding the update. `reload_server` probes and
loads that file under its existing version checks. `get_installation_info`
reports it as `runtime.executable_path` and probes it for `binary_on_disk`, so
`newer_than_running` reflects the pending update. Other platforms, and a
Linux binary that was not replaced, are unaffected.

## Unreleased: an omitted reference keeps the library prefix (patch release)

`add_schematic_component` and `batch_place_components` wrote a bare `?` when
the caller passed no `reference`, dropping the library symbol's prefix.
`annotate_schematic` then numbered the symbol `1`, and a `#`-prefixed symbol
such as `power:PWR_FLAG` lost the `#` that keeps it off the board (#669).

The default is now the library `Reference` property plus `?` (`R?`, `#FLG?`),
as eeschema places a symbol, so annotation yields `R1` and `#FLG01`. It
appears in the written symbol, its `(instances …)` records and the response's
`fields.Reference`. A library symbol with no `Reference` property still gets
`?`. An explicit `reference` is unchanged, and so is `batch_place_components`'
failure entry, which still reports `"reference": "?"` for an entry that named
none.

## Unreleased: `run_erc` reports coordinates that can be found on the sheet (minor release)

KiCad's ERC **JSON** writer divided every violation coordinate by 100, from
the release that introduced it (8.0) through 10.0.6: it formatted schematic
internal units through `pcbIUScale` (1e6 IU/mm) where the text report used
`schIUScale` (1e4 IU/mm). `run_erc` reads that JSON, so a pin
`get_schematic_pin_locations` puts at `(100.33, 104.14)` came back from
`run_erc` at `(1.0033, 1.0414)` — a location that cannot be found on the sheet
(#541). Upstream fixed it in `6d8e1fe` for KiCad 10.0.7
([kicad#25582](https://gitlab.com/kicad/code/kicad/-/issues/25582)).

`run_erc` now checks the `kicad_version` the report states — the binary that
wrote those numbers — and says what it did in a new `coordinates` object:

- `status: "corrected"` — an affected version wrote the report; every `x`/`y`
  was multiplied by 100, and `scale_applied` says so. This is the change a
  caller sees: coordinates from KiCad 10.0.6 and earlier are now 100× larger,
  and match `get_schematic_pin_locations` for the same pin.
- `status: "verbatim"` — KiCad 10.0.7 or newer wrote it; coordinates are
  KiCad's own, untouched.
- `status: "withheld"` — the version could not be placed on either side of the
  fix (no `kicad_version`, an unrecognized one, or a development build, whose
  version cannot date it against the fix). No `x`/`y` is reported at all;
  KiCad's raw numbers ride along as `kicad_reported_x`/`kicad_reported_y` on
  the violation and on each item, deliberately under a name that is not a
  location. `coordinates.reason` says why.

`run_erc`'s optional `output` file changes with it: it used to hold the
filtered violation array alone, and now holds the whole response — the same
JSON the tool returns, with `violations` under that key beside `coordinates`.
That file is the copy handed to another tool or another person, so it must not
carry a coordinate without the block saying what the coordinate is worth. A
consumer of that file reads `<file>.violations` where it used to read the
top-level array.

One case the boundary cannot see: a KiCad built from the 10.0 branch between
the 10.0.6 release and the 10.0.7 one carries the fix but still stamps its
reports `10.0.6`, because `kicad_version` comes from `KICAD_SEMANTIC_VERSION`,
which upstream leaves at the last released version until the release commit
bumps it. Such a build reports correct coordinates and `run_erc` will multiply
them by 100. Nothing in the report distinguishes it from the affected release.
Released KiCad builds are unaffected, and only released builds are the
supported contract: an in-between branch build is outside it (maintainer
decision on #541). If you run a self-built 10.0-branch KiCad, check `coordinates.kicad_version` against your own build and treat a
`"corrected"` status from it as the one case where the correction is wrong.

`pcb drc` has its own report writer and never carried the defect, so
`run_drc`, `get_drc_violations` and every DRC coordinate are unchanged.

A caller that compensated for the scaling itself must stop: read
`coordinates.status` instead, and multiply only when something else says to. A
caller that reads `x`/`y` unconditionally must handle their absence when
`status` is `withheld` — where it previously received a number that could be
off by 100× with nothing saying so. KiCad scales the lengths quoted inside its
own violation *text* the same way ("Horizontal Wire, length 0.1270 mm" for a
12.70 mm wire); Konnect does not rewrite KiCad's prose, and
`coordinates.reason` states that.

## Unreleased: `run_erc` refuses a report it does not recognise (patch release)

`run_erc` decoded kicad-cli's JSON report leniently: a missing or wrong-typed
`sheets` array produced an empty violation list, and a sheet without a
`violations` array was skipped. Zero violations is what a clean schematic looks
like, so a report Konnect did not recognise — the configured `kicad_cli` not
being KiCad's, a wrapper script, a truncated file, a future schema — was served
as `total: 0, errors: 0, warnings: 0` (#581). `run_drc` already refused the
equivalent DRC case.

`run_erc` now returns an error that says what was wrong: no `sheets` array
(naming the top-level keys it found), an empty `sheets` array, or a sheet with
no `violations` array (naming the sheet). kicad-cli writes all three for every
schematic; a blank sheet still reports its root with `"violations": []`
(measured on 10.0.5), so a real ERC run is unaffected. Fields the schema leaves
optional (`items`, `pos`, `uuid`) stay optional. No argument or success-path
response field changed.

## Unreleased: placement stops trusting the outline's bounding box (minor release)

`score_placement`, `auto_place_from_schematic` and
`refine_placement_force_directed` treated every Edge.Cuts outline as its
bounding box (#594). On a concave, notched, rounded, rotated or
multi-boundary board, a part could sit inside the bounding box but off the
board and still score as inside it, or be placed there.

Konnect now classifies the outline. It is `rectangular` only when it is
provably an axis-aligned rectangle: a single `gr_rect`, a four-vertex
`gr_poly` whose edges are the rectangle's four sides in order, or four
`gr_line` segments that are its four sides, each once. Any other outline
that parses is `unproven`, and there is no containment engine for those
shapes: the bounding box is reported as advice, never as proof.

- **`score_placement`** adds `outline_shape` (`"rectangular"`, `"unproven"`
  or `"missing"`) and `outline_unproven: bool`. On an unproven outline the
  `outside_outline` hard failure and the connector-edge check are skipped,
  and the verdict is the new `outline_unproven` instead of `pass`. Verdict
  precedence is `hard_fail`, then `outline_missing`, then
  `outline_unproven`, then `pass`. A rectangular outline scores exactly as
  before.
- **`auto_place_from_schematic`** and **`refine_placement_force_directed`**
  refuse an unproven outline with `error.kind: "plan_blocked"`, naming the
  operation and the advisory bounding box, whether `dry_run` or apply was
  asked for. Nothing is planned or written. A rectangular or missing
  outline behaves as before.
- **`place_decoupling_caps`** reports `outline_unproven` in its planned
  verdict and blocks application on an unproven outline. A dry-run can
  expose the blocked plan, but its advisory bounding box cannot authorize
  a write.

No argument changed. A caller that treated `score_placement`'s `pass` as the
only non-failing verdict must also handle `outline_unproven`. On such a
board, place parts with small explicit moves and check the saved board with
KiCad DRC.

## Unreleased: configuration tools refuse a file they cannot use (minor release)

`load_user_config`, `save_user_config`, `load_project_config`,
`save_project_config`, `get_effective_config`, `add_design_rule` and
`list_design_rules` treated a preferences file that failed to parse, or failed
to read for any reason, as if it did not exist. The load answered with
Konnect's defaults and said "User preferences loaded."; the next save then
wrote those defaults, plus the one key being set, over the user's file (#580).

A configuration file now has four states that are never merged:

- **absent** — the defaults, and the response says so: `source: "defaults"`
  (`"file"` otherwise). `load_user_config` still leaves the defaults on disk
  for the user to edit, and reports `persisted: true|false` with
  `persist_error` instead of discarding a failed write. `load_project_config`
  writes nothing, as before.
- **loaded** — unchanged.
- **malformed** (invalid JSON, or a root that is not an object) and
  **unreadable** (permissions, a directory at the path, invalid UTF-8) — a
  structured refusal, `error.kind: "invalid_configuration"`, carrying `path`
  and a `reason` starting `malformed_json:` or `unreadable:`. Nothing is
  written. Repair or move the file and retry.

The saves (`save_*_config`, `add_design_rule`) refuse in the same two states,
keep every other key, persist with an atomic conditional write against the
text that was read (an atomic no-clobber create when there was no file), and
answer from the file as read back. They add `path` and `created`. A
persistence error, including the conditional writer's `conflict`, is
`mutation_outcome_uncertain`: that writer reports a conflict both before a
replacement and after one whose readback differs, so the response does not
claim nothing was written — read the file before retrying. The one no-write
statement is a file that appears while Konnect is creating one, which is a
`conflict`. `get_effective_config` and `list_design_rules` add `sources:
{user, project}` (`"file"`, `"defaults"`, or `"not_configured"` when there is
no project directory) and refuse, naming which file, rather than merge
defaults in place of one that cannot be used.

No argument changed. A caller that relied on a broken preferences file being
silently reset must now repair or remove it.

## Unreleased: `get_schematic_component` and `list_schematic_components` return every property (minor release)

Both tools answered from a fixed list of keys, so neither reported a custom
property such as `LCSC` or `MPN` (#679).

Each now carries one `properties` object: every property on the placed symbol
by name, standard and custom alike. `get_schematic_component` reads it from the
lowest-numbered unit, the unit that already supplies `x`, `y` and `uuid`; each
`list_schematic_components` row reads its own unit. A name repeated on one
symbol reports its first value, the one `value` and `footprint` are read from.

No tool, argument, or existing response field was renamed or removed.

## Unreleased: `add_power_symbol` snaps to the schematic grid (patch release)

`add_schematic_component` and `batch_place_components` snap the requested
position to KiCad's 1.27 mm schematic grid; `add_power_symbol` wrote it as
given (#662). Wires and labels are snapped too, so a power symbol left off the
grid could not be reached by them: ERC reported the endpoint off grid and the
power pin unconnected.

`add_power_symbol` now snaps like the other two placers. No argument or
response field changed. `x` and `y` in the response were already read back
from the committed file, so they now report the snapped position. A request
that was on the grid, which includes any pin endpoint of a placed component,
lands exactly where it did before; only an off-grid request moves, by at most
0.635 mm on each axis.

## Unreleased: `update_pcb_from_schematic` names every footprint it cannot place (minor release)

One library footprint the typed placement path cannot carry (custom-shape pads
today) turned the whole dry run into a `conflict` with a single diagnostic that
named neither the footprint nor a part: `reference: null`, no footprint id, and
preparation stopped at the first failure, so a second unusable footprint stayed
hidden until the first was replaced. Separately, a connected pad the footprint
does not have was checked only during apply, so a dry run could say `ready` for a
plan whose apply then failed with `footprint J601 has no pad 3`.

Both are now found while planning, and named. Status is still `conflict` and
nothing is planned or applied.

- Every diagnostic gains `references`, the list of every part it concerns, and
  `footprint_id`, the library footprint it is about or `null`. `reference` keeps
  its meaning: the one part concerned, or `null` when there are several or none.
  For the existing single-part diagnostics `references` holds that one part.
  This includes the single `preflight_conflict` diagnostic of a refusal before
  any plan exists (saved hierarchy, netlist export, IPC preflight), which used
  to carry only `code` and `message` and now carries `reference: null`,
  `references: []` and `footprint_id: null` as well.
- There is one diagnostic per footprint that cannot be prepared, listing every
  part that needs it. Its `code` says which stage failed, in the vocabulary
  `update_footprints_from_library` already uses:
  `footprint_library_resolution_failed` (the library id does not resolve),
  `footprint_library_read_failed` (the file cannot be read) and
  `unsupported_library_footprint` (it holds something Konnect cannot place).
  **Changed value:** the custom-pad case was reported as
  `footprint_library_resolution_failed`, although the library resolved; it is
  now `unsupported_library_footprint`.
- New code `footprint_pad_missing`: the schematic connects a pad the library
  footprint (for an addition) or the live footprint (for an update) does not
  have. It carries `reference` and `footprint_id`, and the message names the pads.

Callers do not change their requests. A caller that matched
`footprint_library_resolution_failed` to detect custom-shape pads should match
`unsupported_library_footprint` instead. Custom-shape pads are still not
supported; the fix is that the refusal now says which footprint to substitute
and for which parts.

## Unreleased: `get_layer_list` and `get_netclasses` answer about the live board (minor release)

Both tools previously parsed the saved `.kicad_pcb` unconditionally. A board
open in KiCad with unsaved changes was therefore answered from the file on
disk, and nothing in `get_layer_list`'s response said so.

Both now take an optional `board_source` selector:

- `auto` (the default, and what an existing caller gets) uses the exact board
  KiCad holds open, and reads the saved file only when the response can state
  why no live observation was used;
- `live` returns a structured error unless the exact board is open in a
  reachable KiCad;
- `saved` inspects the last saved file and reports that unsaved editor changes
  are excluded.

Under `auto` and `live`, a query that fails after KiCad has positively
identified the board — a rejection, or an editor this session had reached that
is no longer reachable — is returned as an error rather than answered from the
saved file.

Under `live`, a reachable KiCad that holds some other board returns the
established `wrong_document` error naming the boards it does hold, rather than
a generic unavailability.

A KiCad running with no PCB editor open — the project manager alone, which
refuses `GetOpenDocuments` itself — is not a live board and never identified
one, so `auto` answers from the saved file and reports
`no_pcb_editor_at_endpoint` (or its `…_with_editor_lock` /
`…_with_uninspectable_lock` forms). `live` refuses. A board this server
observed live before that editor closed is the exception and still refuses, as
`unsafe_file_fallback`. Mutating tools treat this state exactly as they did
before it had a name.

An endpoint whose build does not implement `GetOpenDocuments` at all falls back
the same way, under its own reason `open_documents_unimplemented_at_endpoint`
(with the same two lock forms). It is reported separately because it is not
evidence about KiCad's editors: nothing was identified, and a board may still
be open with unsaved changes behind a command that was never answered.

Both responses gain a `sources` object naming the origin of each domain
(`ipc`, `saved_board`, `project_file`, `derived`, `unavailable`) and a
`source_evidence` object carrying `board_state`,
`excludes_unsaved_editor_state`, a machine-readable `reason` and its prose
`detail`. `get_layer_list` additionally reports `copper_layer_count` and a
per-layer `display_name`; its `id`, `type` and `user_name` remain file-backed
and are `null` for a layer the live editor has enabled that the saved file does
not carry. `get_netclasses` keeps its existing `nets_source` string, whose
wording now also covers the live case.

`get_layer_list` also refuses, rather than answering, when KiCad returns an
`AS_OK` with no enabled-layer set: no board has zero enabled layers, and
reporting that non-answer as a live stackup of nothing would be a confident
lie about a board whose real stackup is in the file. A layer whose *name*
KiCad declines is different — the enabled set it did give still stands, and
that layer reports its canonical name.

The `display_name` lookups are one IPC round trip per layer, and together they
get ten seconds of KiCad's time. That is a bound on the waiting, not only on
when the last lookup may start: the lookups stop once it is spent, and each one
that starts waits at most what is left of it rather than the client's usual
30-second reply timeout. A live read of a KiCad that slows to a crawl therefore
returns inside the bound, with `display_name: null` on the layers it did not
get to and the canonical `name` on every layer as always.

`error.kind: "unsafe_file_fallback"` can now be returned by a read. It carries
the same `reason` as the write path — the fact is the same one — but nothing
was going to be written: reporting the saved file as current is the unsafe act
it refuses. `board_source: "saved"` inspects that snapshot deliberately.

Callers that want the previous behaviour exactly should pass
`board_source: "saved"`.

## Unreleased: `add_power_symbol` spells designators as eeschema does (patch release)

`add_power_symbol` numbered its hidden designators `#PWR001`, `#PWR002`, and
past ninety-nine `#PWR100`. eeschema writes the prefix, a `0`, then the number:
`#PWR01`, `#PWR010`, `#PWR0100`. `annotate_schematic` already follows eeschema,
so one sheet could carry both spellings of the same series.

`add_power_symbol` now uses the same rule. The `reference` it reports, and
writes to the `Reference` property and to each instance record, changes for
numbers 1 to 9 (`#PWR001` becomes `#PWR01`) and from 100 upward (`#PWR100`
becomes `#PWR0100`). For 10 to 99 the two spellings are the same text. No field
is added, removed or renamed.

Designators already in a file are not rewritten. The older spellings still
count toward the free-number search, so a sheet holding `#PWR001` and `#PWR002`
is handed `#PWR03`, never a duplicate. A caller that matched the literal text
`#PWR001` should read `reference` from the response instead.

## Unreleased: force-directed refinement refuses unsafe plans

`refine_placement_force_directed` is deprecated as a recommended bulk-cleanup
workflow. Its global-net spring model can pull one footprint toward every
other footprint sharing a board-wide rail, and a non-converged plan previously
applied without proving that it improved placement.

Dry-run responses now include `plan_status`, `blocking_reasons`, and
`displacement_mm` for each planned move. A plan is blocked when it does not
converge, does not improve the shared placement score, retains a hard-fail
verdict, places a courtyard outside the board outline, exceeds the optional
positive `max_displacement_mm`, or omits that limit. Dry-run still returns a
blocked plan for diagnosis. Apply mode returns structured `plan_blocked` before
the first mutation, and therefore requires `max_displacement_mm` even though
the argument remains optional for diagnostic dry-runs.

Use bounded explicit `move_component` / `rotate_component` operations derived
from schematic function, with `score_placement` and KiCad DRC after each small
batch, instead of treating the deprecated heuristic as an automatic placer.

## Unreleased: hierarchical sheets open without KiCad repair (patch release)

`add_hierarchical_sheet` and `duplicate_sheet` previously omitted canonical
KiCad 10 sheet defaults and the root schematic's page-one instance/footer
records. CLI ERC and PDF export still succeeded, but opening the generated root
in Eeschema displayed an automatic-repair warning and changed the file on save.

New and duplicated sheets now carry the defaults observed in a real KiCad
10.0.6 repaired-save, and a hierarchy root gains `sheet_instances` and
`embedded_fonts` only when those records are absent. Existing footer records
are preserved. Callers do not need to change their requests.

## Unreleased: `place_decoupling_caps` requires exact references

`place_decoupling_caps` no longer discovers capacitors by looking for any net
shared with the target IC. A board-wide net such as GND made that inference
select unrelated parts and could generate a row far outside the board.

Callers must now supply a non-empty `capacitor_references` array containing the
exact existing footprints to move. Those references are trusted as the
caller's design intent; Konnect does not apply a reference-prefix or value
heuristic to second-guess them. Missing, duplicate, unknown, or geometrically
unplaceable references return structured invalid input before planning.

Dry runs now report `plan_status` (`applicable` or `blocked`) and
`blocking_reasons`. A target outside the board outline, a non-improving score,
or a newly introduced hard failure blocks the plan. Apply mode evaluates the
same plan and returns a structured `plan_blocked` error with the same reasons
before writing. Existing net-inference callers must choose the exact references
from schematic evidence and pass them explicitly.

## Unreleased: component replacement preserves pin junction and no-connect intent

`replace_component` previously changed a placed symbol's library identity and
reported success without re-evaluating the junction dots at its old and new
pin endpoints. A replacement whose new pin landed on a wire could therefore
look connected while remaining absent from KiCad's netlist; a pin that left a
wire could strand an unjustified dot.

Replacement now reconciles the whole old/new pin-endpoint difference and
commits the symbol, carried no-connect markers, and junction changes in one
conditional atomic write. A no-connect marker follows a protected pin only
when the old pin maps to exactly one new pin with the same placed-symbol UUID,
unit, and pin number. Local geometry is intentionally allowed to change;
removed, renumbered, or duplicated protected pins return a structured refusal
before writing instead of guessing correspondence.

The response gains `junctions_added_count`, `junctions_pruned_count`,
`no_connects_moved_count`, and `no_connects_moved`. Existing component fields
are now bound to the selected UUIDs and read back from the committed file. An
unprovable committed result returns `mutation_outcome_uncertain` rather than
echoing the requested library identifier as proof.

## Unreleased: region moves preserve pin junction and no-connect intent

`move_region` previously translated every selected symbol unit and reported a
successful placement without re-evaluating the junction dots at any moved pin.
A pin moved onto the interior of a wire therefore looked connected in
eeschema but remained unconnected in KiCad's netlist; a pin moved away left an
unjustified dot behind. No-connect markers were also left at their old
coordinates.

Region movement now treats the selected units as one placement change. It
carries no-connect markers by stable pin identity, reconciles the whole-sheet
symmetric pin-endpoint difference once, and commits symbols, markers, and
junctions in one conditional atomic write. Whole-region reconciliation is
important when selected pins swap coordinates: processing the symbols one at
a time could briefly invent or remove a dot that remains justified by the
complete move.

The response gains `junctions_added_count`, `junctions_pruned_count`,
`no_connects_moved_count`, and `no_connects_moved`. Returned placements are
read back from the committed file. If a marker cannot be followed one-to-one,
the tool returns a structured `ambiguous_target` or `stale_target` error and
leaves the schematic byte-identical. If committed readback cannot prove the
selected UUIDs landed at their requested positions, the tool reports
`mutation_outcome_uncertain` rather than echoing its plan as success.

The tool still moves symbols only; it does not stretch or reroute connected
wires. Re-route the affected nets after a successful region move.

## Unreleased: batch placement preserves pin-on-wire connectivity

`batch_place_components` previously placed a pin directly on the interior of
an existing wire without adding the junction KiCad requires at that point. The
sheet looked connected, the tool reported a complete placement, but KiCad's
netlister left the pin unconnected. Single-component placement already handled
the same geometry correctly.

Batch placement now reconciles every new pin endpoint once after planning the
whole batch and commits the symbols and required junctions in one conditional
atomic write. Its response gains `junctions_added_count` and
`junctions_pruned_count`; existing fields keep their meanings. A batch that
does not change junction state reports zero for both fields.

## Unreleased: `set_active_layer` refuses instead of corrupting KiCad 10 boards

`set_active_layer` previously inserted an `(active_layer "...")` entry into the
board's `(setup ...)` block. KiCad 10.0.6 does not support that document token:
active layer is editor-session state, and a board containing the inserted entry
cannot be loaded.

The tool now returns a structured `unsupported_capability` error and leaves the
board byte-identical. There is no supported replacement call in the bundled
stable KiCad IPC protocol. If v0.12.0 already changed a board, close it, make a
backup, remove only the injected `(active_layer "...")` line, and reopen it.
See [Troubleshooting](TROUBLESHOOTING.md#a-board-no-longer-opens-after-set_active_layer).

## Unreleased: a stale-target refusal is bounded, not one line per symbol (patch release)

Every mutating schematic tool preflights placed-symbol instance metadata. When
that check refused, `error.reason` carried one `"{reference}: observed [...],
expected [...]"` line per stale symbol. A sheet goes stale as a whole — copy a
`.kicad_sch` to a new filename stem and every symbol records the old project
name — so the answer repeated one fact once per symbol: 18 535 B of `reason` and
a 37 301 B response for a 46-symbol sheet, growing linearly with the sheet (#592).

`reason` now names the expected instance identity once, states how many of the
sheet's placed symbols are stale, and groups the symbols by their diagnosis,
naming at most three symbols and five distinct diagnoses before counting the
rest. Instance lists themselves are never sampled — an elided path is one the
caller cannot write back:

```text
placed-symbol instance metadata disagrees with project 'demo': 46 of 46 placed
symbols are stale; every symbol must record exactly [demo:/<root>/<sheet>];
RV201, C201, R203 and 43 more (46 symbols): observed [old:/<root>/<sheet>]
```

The same sheet now answers in 1 373 B. Symbols that disagree with each other
keep separate entries, so a mixed sheet still names each distinct failure.

The guard itself is unchanged: the same documents are refused, `error.kind`
stays `stale_target`, `error.target` is unchanged, and nothing is written. Only
the `reason` text — and the `message` that interpolates it — is shorter. Callers
matching on `error.kind` need no change; a caller parsing individual symbols out
of `reason` should read the sampled identities and counts instead, or inspect
the file. `reason` remains prose for a human or a model, not a parsed field.
## Unreleased: a placement change carries the no-connect on the pin it moves (minor release)

A no-connect marker is a sheet item at a coordinate, so
`move_schematic_component`, `rotate_schematic_component` and
`bulk_move_schematic_components` used to leave it where it was while the pin it
protected moved away. The junction pass then saw
an unprotected pin, and where that pin had landed mid-span on a wire it wrote a
dot — putting the pin the caller had explicitly declared unconnected onto that
net (#626). ERC reported the stranded marker; nothing reported the new
connection.

All three now treat the marker as intent attached to a pin. The marker is
followed by symbol instance UUID, unit, pin number and library pin geometry —
never by coordinate coincidence alone — and moves in the same write as the
symbol, so the junction pass sees it at the arrival point and adds no dot.

All three responses gain `no_connects_moved_count` and `no_connects_moved`, an array
of `{ uuid, from: { x, y }, to: { x, y } }` read back from the written file.
A placement change that carries nothing reports `0` and `[]`. No existing field
changes meaning, and `junctions_added_count` on a move or bulk shift can now be
`0` where it was `1`, which is the fix.

`move_region` and `replace_component` now inherit this contract together with
their whole-mutation junction reconciliation as documented above (#623,
#625). `batch_place_components` reconciles its newly placed pins as documented
above (#622).

A placement change that cannot follow a marker one-to-one now **refuses before
writing** instead of orphaning it:

- `ambiguous_target` when the pins under one marker land on different points —
  two pins stacked on it with only one of them moving — or when carrying it
  would stack two markers on one point. `target` names the marker and its
  position; `candidates` name the competing pins or markers.
- `stale_target` when the sheet cannot answer for the marker at all: a
  `lib_symbols` lookup that failed, a placed symbol with no UUID, or a marker
  with no UUID to follow.

A refusal leaves the file byte-identical. The remedy depends on which one it is:

- For `ambiguous_target`, delete or replace the competing marker with
  `delete_no_connect` / `add_no_connect`, then repeat the placement change.
- For `stale_target` naming unresolved pin geometry, repair the sheet rather
  than the marker: the refusal is sheet-wide, so **one** placed symbol whose
  `lib_symbols` entry is missing blocks every placement change on a sheet that
  has any no-connect, including changes nowhere near a marker. An unresolvable
  symbol means Konnect cannot tell which pins sit under a marker at all, and
  `delete_schematic_component` already refuses the same way for the same
  reason. Re-embed the definition (re-place the symbol, or restore the
  `lib_symbols` entry) and retry.
- For `stale_target` naming a marker with no UUID, delete and re-add that
  marker so KiCad's writer gives it one.

## Unreleased: explicit live-board synchronization for CLI DRC

`run_drc` and `get_drc_violations` accept `sync_live_board: false` and
`refill_zones: false` by default. Existing calls continue to check the saved
file without requiring IPC. To check recent editor changes, finish other
mutations first and call either tool with `sync_live_board: true`. Konnect binds
the exact requested open board, optionally refills and waits for KiCad to stop
returning `AS_BUSY`, saves that same document, verifies its native snapshot
against the saved file, and only then runs CLI DRC. A changed source during DRC
invalidates the result rather than being reported as synchronized evidence.

Both summaries add `source: "saved_file"`, `live_board_synced`,
`zones_refilled`, and `zone_refill_source` (`"ipc"`, `"kicad_cli"`, or null).
These do not turn CLI DRC into an unsaved in-memory check. Without synchronization,
CLI zone refill is analysis-only and does not save the open editor's board.
Standalone `refill_zones` now binds its requested board, waits for completion,
returns a structured refusal on failure, and reports `saved: false` on success.

Wrong targets and unavailable IPC stop before mutation/CLI. Once refill/save
has been attempted, failed or unproven work returns `mutation_outcome_uncertain`
with the requested path and operation. Inspect/reconcile the editor and saved
file before retrying; Konnect does not replay a possibly applied mutation or
fall back to a different board. See [DRC synchronization](DRC_SYNCHRONIZATION.md).

## Unreleased: `rotate_schematic_component` reconciles junctions (minor release)

A turn relocates a symbol's pin endpoints exactly as a move does, but only
`move_schematic_component` re-judged the junction dots at the points its pins
left and arrived at. A pin turned off a wire left its dot behind with nothing
to justify it, and — the half that changes the design rather than the picture —
a pin turned *onto* a wire mid-span got no dot, so KiCad left it off the net it
visibly touches (#615).

`rotate_schematic_component` now makes the same reconciliation call, with the
same rules: a dot is pruned when nothing is left to justify it, and one is
added only where a pin has landed mid-span on exactly one wire with no
no-connect flag at the point.

The response gains the two keys the move has always carried, always present:

- `junctions_added_count`
- `junctions_pruned_count`

Both are derived from the reconciliation that actually ran, not predicted. No
argument changed and no existing response key changed in name, shape or
content. A caller that reads only the old keys is unaffected; one that assumed
a turn never touches junction dots will now see the dots it used to have to
repair by hand.

Sheets a previous version left behind are not migrated by this change. A
stranded dot costs no connectivity and can be deleted at leisure; a *missing*
dot does cost connectivity, and the repair is `add_junction` at the pin's
coordinate, or re-running the turn.

## Unreleased: fixed tool arguments reject unknown keys (patch release)

Following #551's validator, #546 closes fixed tool argument records before
advertising and compiling their schemas. Unknown top-level arguments and unknown
fields in fixed nested records now return `invalid_argument` before a handler
runs. For example, use `query` rather than `part_name` in `search_symbols`, and
`rotation` rather than `rotaton` in `create_footprint.pads`. A missing required
field still takes precedence over other validation errors. Correct the named
field using the current `tools/list` schema, then retry; a refusal writes nothing.

Intentional caller-keyed maps remain extensible: schematic custom `fields`,
field-name keys in `field_placements`, routing `net_map`, and template
`net_mappings`. Fixed placement records inside `field_placements` are closed.
Arbitrary configuration `value` data remains unrestricted. The optional footprint
model `offset`, `scale`, and `rotate` records now declare numeric `x`, `y`, `z`
fields; omission keeps the existing coordinate defaults.

Previously ignored extension keys on fixed records are no longer accepted.
Tool authors must explicitly declare `additionalProperties: true` or a value
schema for intentional caller-keyed maps. Catalogue tests inventory those
exceptions. This changes refusals, not success-response shapes or tool counts.

## Unreleased: `annotate_schematic` reports what it did, and numbers the way eeschema does (minor release)

`annotate_schematic` returned the string "Annotation complete." whatever it
had done, including nothing: two symbols that already shared a designator were
never candidates, the file was left byte-identical, and KiCad's netlister then
merged them into one component (#454). It also rewrote only the
`(instances …)` reference of a `?` symbol and left its `(property "Reference"
…)` behind, so KiCad and Konnect's own readers disagreed about the designator.

The response is now JSON, with the shared `outcome` envelope:

- `assigned` — one entry per `(uuid, unit, project, path, from, to)` that was
  written;
- `project` — the project whose instance records were annotated; `paths` —
  its sheet instances in the file; `duplicates_before` and
  `unannotated_before` — what the file looked like; `outside_project` —
  symbols whose instance records name only other projects, left untouched;
- `unresolved` — designator groups the tool will not decide for you, each with
  its `project`, `paths`, `uuids` and a `reason`;
- `written`, `dry_run`, `resolve_duplicates`, `remaining_unannotated`;
- `outcome.status` is `complete` only when the committed file, read back, has
  no `?` and no duplicate in the project; `partial` when `unresolved` is
  non-empty; `failed` when the tool refused before writing; `uncertain` when
  the write or the readback could not be proven.

A caller matching "Annotation complete." must update. No argument was renamed
or removed. Persistence conflicts return `mutation_outcome_uncertain` with an
`uncertain` outcome and `inspect_target` retry scope, not a no-write refusal:
the conditional writer can detect a conflict either before replacement or
after replacement during readback, without distinguishing that timing in its
error. Reload and inspect the schematic before retrying; applied work is not
known on this path and the response does not claim that nothing was written.
Three optional arguments are added: `resolve_duplicates` (default
false) renumbers all but the first of each group of separate parts sharing a
designator, in ascending X, which is what eeschema's "Reset existing
annotations" produced on the fixture; `dry_run` (default false) returns the
plan without writing; `project` (string) names the project whose instance
records to annotate.

References are unique across a project (KiCad's flat list), so numbers are
reserved per project across every sheet instance the file carries: a reused
sheet's instances each get their own number, and a designator shared across
instances is a duplicate unless it is the units of one package. Exactly one
project's instance records are annotated — the schematic's owning project (its
`.kicad_pro`, resolved the way #189 resolves ownership), else the only project
the file names, else `project` — and anything ambiguous is refused with the
candidates (`invalid_argument`, field `project`). Other projects' records are
never edited. Multi-unit parts are recognised from the embedded library
definition: units with the same definition and value, distinct within the
declared unit count, are one package. Unannotated units of one package get one
shared number; a shared designator that could be a package (a unit repeats, is
out of range, the values differ, or the definition is missing) is never
renumbered, even with `resolve_duplicates`, and is reported with a reason.
When the owning project is proven, the numbers used on its other sheets are
reserved by walking the sheet tree from the root (`other_sheets_consulted`
lists them; `other_sheets_unreadable` names any that could not be read), so a
child sheet annotated on its own never hands out a number the root owns.
Duplicates that already exist across sheets are not detected or renumbered
here; annotating a hierarchy from its root is tracked in #463.

Numbering now follows eeschema's Tools → Annotate defaults, measured on
eeschema 10.0.5 rather than assumed: ascending X per sheet instance, the first
free number for a prefix (a gap between `R1` and `R3` is filled; before, the
next number was always the maximum plus one), and `#`-prefixed designators
spelled `#PWR01`, `#PWR010`, `#PWR0100` as eeschema spells them (before:
`#PWR1`). Both places a designator lives are written.
## Unreleased: `rotate_schematic_component` carries field text round (patch release)

`rotate_schematic_component` wrote the symbol's new angle and nothing else.
A field's `(at …)` is an absolute sheet coordinate, not an offset from the
body, so Reference and Value stayed where the old orientation had put them:
a `Device:LED` placed horizontally and then turned to 90° kept its designator
2.54mm above the origin, which is the middle of the vertical body and the wire
into its anode (#612).

The turn now rotates each field's position about the symbol origin, so a
symbol placed unrotated and turned afterwards ends up field-for-field
identical to the same symbol placed at that angle outright — the placement
path has transformed its anchors since #101. A reflected body turns its fields
the opposite way, matching the rotate-then-mirror order a placement uses —
counting axes, not the token's presence, so `(mirror xy)` (two reflections, a
proper 180° turn) and `(mirror none)` turn the unreflected way.

A field's stored *angle* is unchanged, and deliberately so: KiCad adds the
symbol's rotation to it when drawing, so turning the angle here would draw the
text at twice the angle.

No argument and no response key changed. A caller that positioned a field by
hand keeps that offset, carried round with the body rather than reset — the
offset rotates, so its absolute coordinates change.
`reset_schematic_field_positions` remains the only tool that discards a manual
offset and puts fields back on their library anchors; it is also the repair
for sheets a previous version left behind, and it already accounted for
rotation.

## Unreleased: `trace_from_point` reports pins and junctions (minor release)

`trace_from_point`'s answer to "what is at this point" listed wires and labels
only. A component pin and a junction dot at the same coordinate were omitted,
and no `pins_here` or `junctions_here` key was present to be empty, so a caller
could not tell the two had been skipped (#539).

The response gains two arrays, always present:

- `pins_here` — every placed pin at the point, each carrying `reference`,
  `pin`, `pin_name`, `electrical_type`, `x` and `y`, spelled as
  `find_orphan_items` already spells them. Pins stacked on one point are all
  reported. Only the unit actually placed contributes, so a multi-unit symbol
  never answers with another unit's pins.
- `junctions_here` — every junction dot at the point, as `x`/`y`.

`x`, `y`, `net`, `wires_here` and `labels_here` are unchanged in name, shape
and content, and the `tolerance` argument governs the two new arrays exactly as
it governs the existing ones. A caller that reads only the old keys is
unaffected; one that treated the absence of `pins_here` as "no pin here" was
reading a key that never existed.

`tolerance` is now declared `exclusiveMinimum: 0` and refused with a structured
`invalid_argument` when it is zero, negative or not a number — previously any
value was accepted. `tolerance: -1` used to answer successfully with `net`
named and all four `*_here` arrays empty: the net comes from the shared net
graph, which resolves at its own fixed tolerance and never saw the argument, so
the response asserted a net at a point it also reported as bare. The argument
still does not reach `net`; what changes is that a value which can only produce
empty evidence is no longer answered. `find_orphan_items` already refused the
same input.

Hierarchical sheet pins and no-connect flags can also sit on a point and are
still not reported. The tool description now names the four kinds it does
report, and says so, rather than promising "what is at that point" in the
abstract.

## Unreleased: tool input schemas are enforced at dispatch (patch release)

Konnect now compiles and caches every advertised Draft 2020-12 tool-input
schema and validates calls before invoking either a domain handler or a
meta-tool. A malformed present option no longer looks like omission and cannot
silently select the option's default.

Calls newly return a structured `invalid_argument` naming the failing field
when they contain a wrong JSON type, a fractional value for an integer field,
a declared out-of-range value, or an unknown property inside an object that
explicitly declares `additionalProperties: false`. Nested fields use paths such
as `components[0].unit` and `graphics[0].colour`. Objects without a closed
schema remain open; this change does not invent new restrictions that the
served schema does not declare.

JSON numbers `2` and `2.0` both satisfy an integer schema; `2.7` does not.
Omitted optional arguments and their existing defaults remain compatible.
`add_schematic_component`, `batch_place_components`, and `replace_component`
now declare `unit >= 1`. `add_hierarchical_sheet` and `edit_sheet` now declare
and directly enforce `width > 0` and `height > 0`; refusals occur before a
schematic write or child-file creation. Correct the named field and retry.

Tool authors now get an immediate failure while constructing the catalogue if
an advertised schema cannot compile. Catalogue conformance tests cover schema
compilation, cached reuse, closed nested objects and unions, declared bounds,
wrong-typed options, integer-number compatibility, and no-write-on-refusal.

## Unreleased: placement preserves library Value and Footprint (minor release)

`add_schematic_component`, every entry of `batch_place_components`, and
`add_power_symbol` now copy the resolved library symbol's `Value` and
`Footprint` onto the placed instance (#506). Previously, placement derived
`Value` from the name after `:` in `lib_id` and always wrote an empty
`Footprint`, even when the embedded library definition already carried both.
KiCad's netlister reads the instance fields and does not fall back to that
embedded definition, so the old result could have the wrong value and no
`(footprint …)` node downstream.

The single and batch placement schemas gain optional `footprint` arguments.
Explicit `value` and `footprint` values win over the library defaults. An
explicit empty `footprint` therefore clears a library assignment. A library
whose Footprint is genuinely empty, such as the generic `Device:R`, remains
empty. If a malformed library omits Value, the historical symbol-name fallback
is retained.

The placed-file readback now binds and verifies both effective fields. The new
optional arguments are backward compatible. Existing response field names are
unchanged, but their `Value` and `Footprint` contents now match the library
rather than Konnect's discarded defaults.

## Unreleased: Windows discovers KiCad's IPC endpoint (patch release)

No tool, argument, or response field changed shape. What changes on **Windows**
is which path a hybrid tool takes, and therefore the value it reports in
`source`.

NNG maps `ipc://` to a named pipe there, which has no filesystem presence, and
discovery probed the candidate path as a file — so it never found anything.
A Konnect launched by an MCP client with no `ipc_address` and no
`KICAD_API_SOCKET` reported the transport unreachable even with KiCad running,
and every hybrid tool took its direct-file fallback while KiCad held the board
open (#529). Discovery now looks the same path up in the pipe namespace.

For a Windows caller this means:

- Tools that reported `source: "file"` with a `fallback_reason` of
  `transport_unreachable` now report `source: "ipc"` when KiCad is running with
  the API server enabled, and their edits go through KiCad rather than to the
  saved file.
- Live-only tools (`update_pcb_from_schematic`, `refill_zones`, the routing
  tools) stop refusing and start working.
- `get_installation_info` reports the discovered endpoint instead of a null one.

Nothing changes on Linux or macOS, where discovery already worked, and nothing
changes for any caller that set the address explicitly. Discovery still only
ever runs at startup, so a server launched before KiCad stays unresolved for its
lifetime — see `docs/TROUBLESHOOTING.md`.

## Unreleased: `check_clearance` adds explicit courtyard spacing (minor release)

`check_clearance` returned the straight-line distance between two footprints'
placement anchors under a description that said "physical clearance". Read as
copper-to-copper spacing, a `21.125` answer stood in for a courtyard gap of
about 3 mm (#410). Footprint size and shape were never considered.

Stage 1 changed nothing about the number and everything about what the response
says it is:

- `measurement: "anchor_to_anchor"` and `anchor_distance_mm` are added; the
  latter is the value `distance_mm` carried.
- `distance_mm` is kept, identical, as a **deprecated** alias, listed in a new
  `deprecated_fields` array so a consumer can see it without reading prose.
- `note` states in words that this is not pad, trace or courtyard clearance.
- The tool description and the directory row no longer claim clearance, and
  point to `run_drc` for the question the old description implied.

Stage 2 adds an optional `mode` argument. The compatibility default remains
`"anchor"`, so existing calls keep the same fields and number. The new
`"courtyard"` mode returns:

- `measurement: "courtyard_bbox_edge_to_edge"` and
  `courtyard_clearance_mm`, measured between the axis-aligned board-space hulls
  of the two transformed, authored courtyards;
- `geometry1` / `geometry2`, including each measured bbox and footprint
  rotation, plus `side1`, `side2`, and the actual `source` (`ipc` or
  `saved_file`);
- `overlaps: true` with a zero distance when the two same-side hulls overlap;
  touching hulls have zero distance and `overlaps: false`;
- a structured unavailable result when either authored courtyard is absent or
  unreadable. Pad and anchor fallbacks are deliberately not substituted;
- `reason_code: "opposite_board_sides"` and `applicable: false` for footprints
  on opposite sides, rather than presenting their projected bboxes as a
  placement collision.

Both modes read a read-only IPC serialization when the requested board is open
in KiCad and otherwise read the saved file. This remains a placement-spacing
tool, not an electrical-clearance oracle: run `run_drc` for copper clearance.
For non-cardinal footprint rotations, the reported bbox is the conservative
axis-aligned hull of the rotated courtyard artwork.

`distance_mm` remains available only in `anchor` mode as a deprecated alias;
this additive release does not remove it. This terminal stage closes #410.

## Unreleased: `update_pcb_from_schematic` reports an unassigned footprint (minor release)

`kicad-cli sch export netlist` writes no `(footprint …)` node for a symbol whose
`Footprint` property is empty, and the sync required one for every component.
One footprint-less symbol — a legitimate state for a generic `Device:R` whose
package has not been chosen yet, and until #506 every symbol Konnect itself
placed — failed the whole sync with *KiCad netlist node is missing footprint*,
naming no component and blocking every other one (#507).

Such a component is now **reported, not fatal**, the way eeschema's own Update
PCB dialog says "footprint not assigned" and continues:

- `coverage.unassigned_footprint` — a `{planned, applied}` count pair beside
  `skipped_by_flag`.
- top-level `unassigned_footprints` — one entry per component: `reference`,
  `value`, `lib_id` (from the export's `libsource`, when present), `symbol_path`,
  and `board_state`: `absent` (nothing is added; the part is not counted under
  `footprints_added`) or `kept` (a footprint with that identity or reference
  already exists on the board and is left exactly as it is — it is counted as
  matched, so it does not appear under `board_only_preserved`).
- A wired pin of such a component is dropped from the plan's net assignments,
  since there is no pad to carry it. Its saved `on_board` / `in_bom` flags
  still apply.

A schematic whose every component is unassigned is a `noop` that still names
them, and a genuine conflict still clears `changes` while keeping the list.

Both additions are additive; `status`, `changes`, `diagnostics` and every
existing count keep their names and meanings. No argument was renamed or
removed.

## Unreleased: IPC health responses say why KiCad did not answer (minor release)

`check_kicad_ui` and `open_project` gain an `ipc_failure` field (#532). It is
`{ "kind", "message" }` when a failure kind was established, where `kind` is
one of `not_configured`, `no_listener`, `access_denied`, `handshake_failed`,
`transport_error`, or `request_failed`. `request_failed` means the request
did not complete and may have reached the endpoint: an explicit KiCad error
status in `message` proves receipt, a receive timeout or malformed reply does
not. `access_denied` means the operating system refused this account; it does
not prove who owns the endpoint. Before this, every one of those
surfaced only as `ipc_responsive: false` or `ipc_available: false`, so a KiCad
that was listening but refused this account looked exactly like one that was
closed.

`ipc_failure: null` means **no failure kind was established**. That happens in
two cases: the Ping succeeded with `AS_OK`, or `check_kicad_ui`'s own
`timeout_seconds` deadline expired before the Ping finished. The second case
still reports `timed_out: true`. A listener that accepts but never negotiates
takes NNG's 10-second limit to report `handshake_failed`, longer than the
default `timeout_seconds` of 5.

No existing field was removed or renamed. Two existing values change wording:

- `open_project`'s `message` for a KiCad that did not answer now depends on the
  kind. Before, every unanswered call returned "KiCad IPC is not reachable.
  Start KiCad and enable the IPC API, or work in file-only mode." That message
  is kept for `not_configured`, `no_listener`, and `transport_error`. The other
  three kinds return:
  - `access_denied`: "The KiCad IPC endpoint refused this account, likely a
    different account or a restrictive ACL; run Konnect as the same
    operating-system user as KiCad. See ipc_failure."
  - `handshake_failed`: "A listener at the KiCad IPC address did not complete
    NNG's handshake, so it is probably not KiCad; see ipc_failure."
  - `request_failed`: "The KiCad IPC request did not complete and may have
    reached the endpoint; a KiCad status in ipc_failure proves receipt, and
    KiCad may still be starting."
- An IPC tool whose dial fails now says in its error text why the dial failed
  ("Nothing is listening there…", "…it refused this account…", "…did not
  complete NNG's handshake…"), instead of one sentence listing every possible
  cause. Callers classifying these errors by type are unaffected. Callers
  matching the old text must update.

## Unreleased: atomic validation for schematic edits (minor release)

`edit_schematic_component`, `add_component_annotation`, and
`group_components` now parse and semantically validate the exact prospective
command result before committing it. A missing UUID, wrong reference, unit,
library, hierarchy path, position, rotation, mirror, requested property, or
field-text placement returns `stale_target` while leaving the schematic
byte-for-byte unchanged. `edit_sheet`, `move_sheet`, `import_sheet_pins`,
`add_sheet_pin`, `edit_sheet_pin`, and `delete_sheet_pin` use the same contract:
their prospective document must contain exactly one sheet with the bound UUID
and its complete serialized state must match the edited intent. `delete_sheet`
must instead prove that the bound sheet UUID is absent. A mismatch refuses the
operation before writing.

Committed-file readback remains an independent backstop. If that second
observation cannot load the schematic or cannot prove the requested component
or hierarchy state, every tool listed above now returns the new structured
error kind `mutation_outcome_uncertain`, carrying `operation`, `path`, and
`reason`. The message explicitly says the file may have changed and must be
reloaded and inspected before retrying. It does not return `stale_target`,
because that kind is used for a pre-commit refusal whose no-write result has
been established.

No tool or argument was renamed or removed. The new error shape is an additive
public response change and is planned for the next minor release.

## Unreleased: `get_netclasses` names the patterns that fit no net (minor release)

`get_netclasses` reported `orphan_patterns` — patterns naming a class that
does not exist — but a pattern whose class exists and which fits no net on
the board was invisible: the class simply governed nothing, and the caller
had to subtract `matched_nets` from `patterns` by hand, which on a class with
several patterns does not even say which one is idle. That is the usual trace
of a renamed net, a pattern carried over from another board, or a glob that
never fitted the net's real name.

One additive response field, `unmatched_patterns`, lists those patterns in
the shape of the project file (`{ "pattern", "netclass" }`), the same shape
as `orphan_patterns`. A pattern is listed in one of the two, never both.
The nets are the ones the tool already reads, so `board_source` applies.
When they are unavailable the field is `null` rather than `[]`, because an empty list
would claim every pattern matched; `nets_source` carries the reason, as
before. The `sources` map gains a matching `unmatched_patterns` key:
`"derived"` when the field was computed from `patterns` and `board_nets`,
`"unavailable"` when it is `null`. Nothing is renamed or removed.

## Unreleased: mirrored schematic placement (minor release)

`add_schematic_component` and every entry of `batch_place_components` accept a
new optional `mirror`, and the schematic component responses gain two boolean
fields. Nothing is renamed or removed, and omitting `mirror` reproduces the
previous behaviour exactly: no `(mirror …)` token is written and the symbol is
placed upright.

`mirror` uses the file format's own vocabulary — `"x"`, `"y"` or `"none"`.
`"x"` negates screen-Y and `"y"` negates screen-X, which is eeschema's meaning
for the tokens it writes, and `"none"` is the explicit spelling of unmirrored,
which KiCad records by omitting the token rather than writing one. There is
deliberately no way to ask for both axes: KiCad stores at most one mirror flag
per symbol and reflecting both is rotation 180, so a pair of booleans would let
a caller request a state the format cannot hold. Mirroring is applied after
rotation, and it does not substitute for rotation 180 on a symbol whose pins
are not symmetric — 180 keeps every pin's coordinates correct but reverses
their visual order along the body.

Any other value is refused rather than dropped. `add_schematic_component`
returns `invalid_argument` naming `mirror` and writes nothing;
`batch_place_components` refuses only the offending entry, reporting it in
`errors` and placing the rest, as it already does for every other per-entry
problem. A caller who misspells the axis is asking for a reflection, so placing
the symbol upright and reporting success is the failure this argument exists to
end.

A placement's field anchors follow the mirror. `Reference` and `Value` are
positioned through the same transform as the symbol body, which previously
hardcoded an unmirrored frame, so a mirrored symbol's field text sat on its
unmirrored side (#101).

Responses add `mirror_x` and `mirror_y`, at the top level and in each `units[]`
entry, for every tool that shares the committed-file component readback:
`add_schematic_component`, `batch_place_components`, `add_power_symbol`,
`edit_schematic_component`, `move_schematic_component`,
`rotate_schematic_component` and `add_component_annotation`. Both are read from
the reparsed committed schematic beside `x`, `y`, `rotation`, `lib_id` and
`units[].field_placements` — never echoed from the request — and the requested
axis is bound as placement intent, so a reflection that did not reach the file
refuses with `stale_target` rather than reporting success. The mutations that
do not change a reflection bind the axis the file already carries, which makes
them assert they left an existing one alone; `add_power_symbol` binds none,
because a power symbol is placed upright.

No tool mirrors an already-placed symbol: changing a placement's reflection
still means deleting it and placing it again. This additive change is planned
for the next minor release; no tool or argument was renamed or removed.

## Unreleased: DRC checks schematic parity on every run (minor release)

`run_drc`, `get_drc_violations`, `run_design_review`, `validate_for_manufacturing`
and `export_manufacturing_package` all run `kicad-cli pcb drc` through one
path, and that path never passed `--schematic-parity`. KiCad gates the parity
test behind that flag; without it, KiCad 10 still writes the `schematic_parity`
key as an *empty* array, so the parser from #245 read "never asked" as
"checked, none found" and every board reported parity `0` (#516). The flag is
now always sent.

Two visible consequences:

- **`schematic_parity` becomes non-zero on boards that reported `0`**, and the
  review and readiness verdicts that fold DRC in change on them. A board whose
  footprints disagree with its schematic — KiCad's own `ecc83` demo included —
  now reports `footprint_symbol_mismatch` / `missing_footprint` /
  `extra_footprint` items under `schematic_parity` and is no longer `READY` /
  `LOOKS GOOD` on that evidence.
- **`null` keeps meaning "not checked", and gains a reason.** With the flag on
  and no root schematic for the board's project, kicad-cli exits 0, prints
  *Failed to fetch schematic netlist for parity tests* to stderr, and writes an
  empty array — the same silent zero, one layer down. Konnect reads that
  statement and reports `schematic_parity: null`, lists it under
  `categories_not_reported`, and adds `schematic_parity_diagnostic` quoting
  KiCad's statement and naming the root schematic the test reads: the one
  sharing the board's file stem, i.e. the board's own project's root. A
  project of a different name beside the board is not consulted, because KiCad
  does not consult it either. A non-empty parity array is always kept as
  KiCad's evidence, whatever that lookup says. Review and manufacturing
  diagnostics carry the same reason.

`schematic_parity_diagnostic` is additive and absent when parity was checked
or when the kicad-cli never reported the category at all. No tool, argument, or
existing field was renamed or removed.

## Unreleased: `add_mounting_hole` uses KiCad's shipped footprint names (minor release)

`add_mounting_hole` wrote `MountingHole:MountingHole_{drill:.1}mm`. KiCad 10
ships no plain `MountingHole_3.2mm` — 3.2 mm exists only as the M3 family — and
spells round sizes without a decimal (`MountingHole_3mm`), so the default call
and every integer size produced a name no stock KiCad resolves (#462).

The lib_id now comes from a table of the footprints KiCad 10 ships (`3.2` →
`MountingHole_3.2mm_M3`, `3` → `MountingHole_3mm`, `4.3` →
`MountingHole_4.3mm_M4`, …), and a drill with no shipped footprint is refused
with `invalid_argument` on `drill_diameter` listing the shipped sizes, before
anything is written. When `MountingHole.pretty` resolves from the machine
(project or global `fp-lib-table`, or a discovered install), the hole placed is
KiCad's own library footprint, as `place_component` would place it; otherwise
Konnect's unplated-hole geometry is written under the shipped name. That
geometry's pad now equals the drill (no `+0.5` annulus), matching KiCad's plain
`MountingHole_*` footprints.

Results add `geometry` (`"library"` or `"inline"`) and, for inline geometry,
`geometry_note`. The `footprint` field is now read back from the saved board
rather than repeated from the request. No tool or argument was renamed or
removed; `drill_diameter` keeps its default of 3.2.

## Unreleased: DRC item ownership (minor release)

`run_drc` and `get_drc_violations` now say what owns each item of each
violation. Every item in `violations`, `unconnected_items`, and
`schematic_parity` gains up to four additive fields:

- `ownership_status`: `resolved`, `uuid_missing`, `not_found`, `ambiguous`, or
  `unavailable`.
- `owner`: `{"kind":"board"}` or a footprint owner with its reference and UUID
  when resolved; `null` for every unresolved state.
- `item_kind`: the board node head when uniquely resolved.
- `layer`: the item's single layer when uniquely resolved.

Ownership is derived only from exact UUIDs in the saved `.kicad_pcb`; it is
never inferred from KiCad's prose. Duplicate UUIDs are `ambiguous` rather than
resolved according to file order. If the saved board cannot be reread or
parsed, every item is marked `unavailable` and the report adds
`ownership_diagnostic` with the reason, while retaining all original DRC
findings.

Footprint ownership does not make a finding false. Footprint-owned `Edge.Cuts`
is fabrication geometry; ownership identifies whether the board or footprint
definition is the likely repair location. KiCad's existing `description`,
`pos`, `uuid`, `severity`, and `rule` fields remain unchanged.

## Unreleased: `create_symbol` draws a symbol body (minor release)

`create_symbol` accepts `graphics`, an array of drawing primitives, at the top
level beside `pins` and per unit inside `units[]`. The vocabulary is
`set_footprint_graphics`'s — `line`, `arc`, `rect`, `circle`, `poly`, with points
as `{x, y}` and `stroke_width_mm` — generated for both tools by one function, so
the two domains cannot drift. Only `fill` differs: a symbol adds KiCad's pale
`background`, which is what the stock libraries use for a body box.
`set_footprint_graphics`'s own schema is unchanged.

**Whether the key is present is itself the contract, and `[]` is present.**
Omitting `graphics` keeps the existing behaviour exactly: the automatic body
rectangle is sized to the pin names, and pins are slid out to the edge it
computes. Supplying `graphics` suppresses that body for that unit — including
`graphics: []`, which asks for a symbol with no body at all and cannot be
expressed any other way. Supplying it also means pin `x`/`y` are written exactly
as given rather than moved, which is the reason the feature exists.

Two consequences follow for callers who combine `graphics` with older arguments:

- A `glyph` on a unit that also supplies `graphics` is not drawn; the response
  carries a warning saying so, rather than discarding the request silently.
- A triangular `glyph` (op-amp, buffer, inverter, schmitt) carrying power pins
  normally moves them to a generated rectangular power unit, because the
  triangle's apex has no room for their names. **With `graphics` supplied that
  split no longer happens**, since a body the caller drew has whatever room they
  gave it, and moving the pins would overwrite the coordinates they supplied. A
  caller relying on the split must omit `graphics` for that unit.

`units[].body` reports `"graphics"` when geometry was supplied, alongside the
existing `"rectangle"` and glyph names. No tool, argument, or existing response
field was renamed or removed.

**Four request shapes that previously returned success now fail**, because each
wrote something other than what was asked for:

| request | before | now |
|---|---|---|
| `rect`, `circle` or `poly` with no `fill` (schema-required) | `(fill (type none))` written | `invalid_argument` naming `graphics[i]` |
| any primitive carrying a key outside its schema | key ignored, the rest drawn | `invalid_argument` naming `graphics[i].<key>` |
| a pin with no numeric `x`/`y` in a unit supplying `graphics` | pin written at `(0 0)` | `invalid_argument` naming `units[i].pins[j].x` |
| `graphics` present but not an array | read as absent; automatic body and success | `invalid_argument` |

Nothing is written to the library file in any of those cases. Callers that
depended on the defaults must now send `fill`, drop the extra key, or supply the
pin coordinates. This additive argument and these refusals are planned for the
next minor release.

## Unreleased: `estimate_cost` and `validate_for_manufacturing` count copper structurally (minor release)

Both tools counted copper layers by finding the substring `signal)` in the
board text, which misses every `power`, `mixed` and `jumper` copper layer and
quoted a six-layer board as two-layer (#461). Both now read the `(layers …)`
table through the same function `get_board_info` uses, so the three tools
report one number for one file.

`estimate_cost` keeps its optional `layers` argument as the count to quote at.
Two additive response fields make an override visible instead of silent:
`board.board_copper_layers` (what the file declares) beside the existing
`board.copper_layers` (what was priced), and a top-level `warnings` array that
names the discrepancy when they differ, or states that the file declares no
copper layers at all. Omitting `layers` now prices at the board's declared
count rather than a substring count clamped to a minimum of two; a board with
no `(layers …)` table reports `0` and a warning rather than an invented `2`.
`validate_for_manufacturing`'s `board_info.copper_layers` changes value on any
board with non-`signal` copper; its shape is unchanged.
## Unreleased: schematic nets resolve by identity (minor release)

One electrical net can carry several names — a rail named by a `+3V3` power
symbol that also has a `VCC` label, a local label on a net that also carries a
global one — and KiCad nets a sheet by name as well as by wire, so two segments
each carrying a `SIG` label are one net. The shared net graph now joins
same-named points, and every audit compares net *identity* rather than a net
name. Where a name is reported it is the one KiCad's netlister would choose:
global label, then power symbol, then local label, then hierarchical label,
ties broken on the name ascending.

Two response shapes change meaning:

- `audit_power_rails.power_nets` lists one entry per **net**, named the way
  KiCad names it. It previously listed one entry per name, so a rail named by
  both a power symbol and a label appeared twice, as did a rail named by two
  power symbols on separate stubs. `summary`'s rail count follows. A consumer
  counting rails gets a smaller, truer number; one matching a specific string
  should match the KiCad name, since an alias may no longer appear.
- `get_connected_items.nets` is sorted and deduplicated, where it was in
  `HashSet` order. Its `labels` array now carries every label on the queried
  component's nets rather than only those spelling a net its winning way, and
  its `wires`/`connected_components` now include items on a net that carries no
  label at all, which were omitted entirely.

Two more tools change what they report, through the shared graph rather than
through any code of their own:

- `find_shorted_nets` keys off the same label-to-root relation, so a net
  carrying more than one name is now reported as a short. On a sheet where a
  rail is named by a power symbol and labelled for readability, that is a new
  finding per such net — five on this change's own fixture (`+3V3`/`ALT`/`VCC`,
  `RETURN`/`GND`, `SYS`/`+5V`/`PULLUP`, `AAA`/`ZZZ`, `MIX`/`MIX_H`), reported as
  one group per net rather than one per pair. It is the same condition KiCad's
  own ERC reports as `multiple_net_names`, and the tool description now says so.
- `points_on_net(name)` resolves the whole merged net, so `get_net_components`,
  `get_net_connections` and `count_net_connections` return the complete net for
  any name on it. Querying an alias — `VCC` on a rail KiCad calls `+3V3` —
  returns everything on that rail rather than the segment the alias sits on.

Findings change with them, in the direction of fewer false positives:
`audit_decoupling`, `audit_power_rails` and `audit_connections` no longer report
a decoupled rail as undecoupled, a rail twice, or a fitted pull-up as missing
when the capacitor or resistor sits on another segment of the same net. The
ground skips read every name on a rail, so a `GND` net that a global label
renames is skipped rather than reported as an undecoupled power rail.

`net_at`-backed reporting — `get_pin_net`, `get_component_nets`,
`trace_from_point`, `export_netlist_summary` — returns a stable name across
processes. For a net with one name the answer is unchanged; for a net with
several, callers that happened to see an alias now always see the KiCad name.

No tool, argument, or response field was renamed or removed. These changes are
planned for the next minor release.

## Unreleased: `find_single_pin_nets` counts pins, not labels (minor release)

`find_single_pin_nets` counted label instances per net name, so an ordinary net
— one label on a wire reaching two or more pins — was reported, and a genuine
single-pin net disappeared as soon as it carried a second label. Membership now
comes from the shared net graph: a net is reported when it reaches **at most one
pin**, zero included, since a label whose net reaches nothing is the orphan label
and the deleted-component stub the tool is sent looking for. Hierarchical sheet
pins count as pins; a power symbol's own pin does not, or the rail reaching
exactly one component pin would be hidden.

Every existing field remains with its existing meaning: `single_pin_net_count`,
and per net `net`, `x`, `y`, and `type`. `type` is still the kind of the *first*
label found, so a consumer matching on it is unaffected.

Results add five fields:

- `pin_count` — pins the net reaches, `0` or `1` for a reported net.
- `label_count` — label instances naming it, the value the old membership rule
  used. A net with no label at all is a different smell, so the count is kept.
- `pins` — the reached pin, as a one-or-zero-element array of the same
  `component_pin` / `sheet_pin` objects the other connectivity tools return.
- `label_types` — every distinct label kind naming the net, sorted. Local labels
  are extracted first, so a net carrying both a local and a global label reports
  `type: "NetLabel"` and says nothing about the global one; this field does.
- `cross_sheet_unverified` — true when any label naming the net can carry it off
  this sheet (global, hierarchical, or a power symbol). The answer is per sheet,
  and a flagged net is a lead rather than a finding. Such nets are still
  reported: a rail reaching one pin on this sheet is worth showing.

**`single_pin_net_count` changes meaning**: it now counts nets reaching at most
one actual pin, not nets named by exactly one label instance. A consumer reading
it as a defect count gets a smaller, truer number and needs no migration; one
that had learned to ignore this tool's noise can stop. No consumer can keep the
old set, since it was wrong in both directions.

No tool, argument, or existing response field was renamed or removed.

## Unreleased: guarded PCB file fallback reports its observed reason

Hybrid PCB mutation tools may use their existing direct-file fallback when
KiCad IPC is unreachable or when a reachable KiCad positively reports that the
requested board is not open. A successful file-path result now includes
`fallback_reason.kind` (`transport_unreachable` or `board_not_open`) and
`fallback_reason.message`; its warning is derived from that same observation.
Existing `source: "file"` and operation-specific fields remain unchanged.

If KiCad answers but any relevant open PCB document identity is empty, bare,
malformed, unresolved, duplicated, or otherwise prevents a complete comparison,
the tool fails closed with structured error kind `ambiguous_open_board` and the
requested `path`. No IPC mutation or file mutation is attempted. Callers should
make KiCad's open documents identifiable, then retry; they must not treat this
error as permission to edit the saved file directly.

## Unreleased: `score_placement` reports interface filter caps (minor release)

`score_placement`'s decoupling deduction no longer fires on a capacitor placed on
a connector's own pins for cable/EMI filtering (#411). A cap beyond its value
family's limit from the nearest shared-net IC is exempted only when a `J*`
connector carries **every** net that cap carries and its courtyard edge is within
that same limit of the cap's center. The cap must be on the connector's face,
unless the connector's pads carrying those nets reach both copper faces — a
plated through-hole pin, not an SMD one.

Results add `interface_filter_caps`: one entry per exempted cap, with
`reference`, `value`, `connector`, `connector_distance_mm`, and `limit_mm`. It is
evidence rather than a score — an exempted cap deducts nothing, and a waiver that
vanished silently would be indistinguishable from a check that never ran. The
array is empty on boards without such caps.

No tool, argument, or existing response field was renamed or removed. This
additive response field is planned for the next minor release.

## Unreleased: type-safe trace deletion (minor release)

`delete_trace` now accepts only a UUID observed in the requested live board's
trace-segment inventory. Via, zone, graphic, footprint, missing, and stale UUIDs
return `stale_target` before `DeleteItems` is sent. A successful call reads the
same board again and refuses success if the segment remains.

The existing `deleted_uuid` field remains, but it is now derived from the
observed segment rather than echoed from the request. Results add
`deleted_type: "trace_segment"`, the observed net/layer/width/endpoints under
`preimage`, and `postcondition: "absent_from_trace_readback"`. No argument or
tool was renamed or removed.

## Unreleased: schematic field text placement (minor release)

`edit_schematic_component` accepts two new optional arguments and returns one
new response field. Nothing is renamed or removed, and omitting both arguments
reproduces the previous behaviour exactly.

`field_placements` is an object keyed by field name — `Reference`, `Value`,
`Footprint`, or any custom property — whose entries each set any of `x`, `y`,
`rotation` and `hide`. An omitted member leaves that aspect as the committed
file holds it, so moving a field cannot change its visibility and hiding one
cannot move it. Coordinates are absolute schematic millimetres as KiCad stores
them, not offsets from the symbol body, and they are not snapped to the 1.27 mm
grid that component placement applies.

Because a field position is absolute it belongs to one placement, so `unit`
names which placed unit `field_placements` applies to. It is required when `x`
or `y` is given and the component has more than one placed unit; that request
is refused rather than writing one coordinate to every unit, which would stack
a multi-unit part's field text on a single point. `hide` and `rotation` without
a coordinate apply to every placed unit when `unit` is omitted.

Visibility is read in both forms KiCad writes: `(hide yes)` as a direct child
of the property, which is what `lib_symbols` definitions carry, and nested
inside the property's `(effects …)`, which is what KiCad writes on a placement.
Writes use the direct-child form; KiCad 10.0.6 treats the two identically.

`units[].field_placements` reports each field's `x`, `y`, `rotation` and `hide`
**as observed in the committed file**, not as requested, and is present for
every property carrying an `(at …)`. Every requested placement is first
compared against the prospective command result; a mismatch returns
`stale_target` without writing. The committed file is checked again before
success is reported. Failure of that second observation returns
`mutation_outcome_uncertain`, explicitly naming the file that may have changed.

A malformed existing placement is refused before anything is written.
`(at …)` is parsed positionally and must carry finite numeric x and y, and a
finite rotation when a third value is present; a placement with more values
than that is refused too. Previously an unparseable token was dropped and the
remaining values shifted left, so a rotation-only edit could commit a position
the file never held.

This additive change is planned for the next minor release; no tool or argument
was renamed or removed.

## Unreleased: committed schematic component mutation readback (minor release)

Schematic component placement, batch placement, field edits and renames, moves,
rotations, annotations, and grouping now bind the selected symbol UUIDs before
writing and build their success responses from one reload of the committed
schematic. Existing response fields remain. Results add observed identity and
placement evidence including `schematic`, `reference`, `uuid`, `lib_id`,
`unit_count`, `units`, `fields`, coordinates, rotation, and instance paths or
references where applicable. Grouping returns the same evidence per component.

Success additionally requires every bound unit's observed unit number, library
ID, project/hierarchy paths, x/y, rotation, and property values to match the
preselected target plus the intended mutation. Placement compares requested
Reference/Value, library and unit, and its tool's coordinate rules (component
placement snaps to 1.27 mm; power placement retains requested coordinates).
Edits preserve the other bound values; moves preserve relative unit positions,
and rotations preserve relative unit angles. Coordinate/angle comparisons allow
only serialization rounding below 0.000001 mm/degrees.

Missing, malformed, stale-revision, or wrong-document identities refuse with
`stale_target`, including mismatched intended values, before edits,
annotations, or grouping are committed. Component-target
resolution and committed readback reject duplicate UUID, reference/unit,
property, or instance identities and conflicting project, instance-unit,
or cross-unit hierarchy records
with the new `ambiguous_target` kind and include their candidates whenever
Konnect cannot prove one top-level symbol per bound UUID and one logical
reference across its units. A post-commit verification failure from edits,
annotations, or grouping returns `mutation_outcome_uncertain`, so inspect and
reload the named schematic before retrying. A move commits the symbol placement
before a separate junction-reconciliation write; if that second write or final
readback refuses, the move can already be durable. This additive response
change is planned for the next minor release; no tool or argument was renamed
or removed.

## Unreleased: connectivity-safe component deletion (minor release)

`delete_schematic_component`, `batch_delete`, and
`batch_delete_schematic_components` now resolve a complete logical component
before writing, remove only no-connect markers owned exclusively by deleted
pins, and reconcile junctions only at affected pin endpoints. Wires and labels
remain, matching KiCad's plain-delete behavior. Selecting one placed-unit UUID
through `batch_delete` deletes every placed unit of that reference.

The existing single-delete fields (`deleted`, `deleted_units`) and batch fields
(`deleted_count`, `deleted`, `errors`) remain. Single-delete results add
`deleted_unit_uuids`, plus count-and-UUID evidence for removed no-connects and
added or pruned junctions. Batch results add `deleted_components` (including
each reference's observed unit count and UUIDs), `deleted_item_uuids`, and the
same connectivity evidence fields. These values come from reloading the
committed schematic rather than echoing requested selectors.

Missing, protected, malformed, stale, wrong-document, or editor-locked targets
refuse with `stale_target` before a write. Duplicate UUID or reference/unit
identities refuse with `ambiguous_target` when Konnect cannot prove a unique
safe deletion. A post-write readback
that still observes a selected reference or UUID also returns `stale_target`;
inspect and reload the saved schematic before retrying because that refusal can
follow a committed write. This additive response change is planned for the next
minor release; no tool or argument was renamed or removed.

## Unreleased: complete schematic placement instances (minor release)

`add_schematic_component`, `batch_place_components`, and `add_power_symbol`
preserve every instance path when the saved root reuses a child schematic.
Existing inputs and response fields remain. Placement results now include
`schematic`, `project`, `instance_paths`, and observed symbol fields (`uuid`,
`added`, `reference`, `value`, `x`, `y`, `rotation`, `unit`). Batch results put
these fields in each `placed` entry; power placement retains `added_power` and
`junctions_added`. Values come from reloading the committed file.

Missing, foreign, duplicate, malformed, or obsolete saved instance paths,
references, or units return `stale_target` with `target` and `reason` before
placement writes. Repair the saved hierarchy and its complete symbol instance
metadata before retrying. Ambiguous
project ownership continues to use the existing `conflict` kind from #189.
If post-write readback cannot verify the target or symbol, `stale_target` may
follow a committed write: inspect/reload the file before retrying to avoid a
duplicate placement. This observes saved files only and does not claim an
atomic snapshot of the complete hierarchy or unsaved editor state.

See [Schematic project ownership](PROJECT_OWNERSHIP.md#placement-instance-validation)
for the acceptance matrix and limits. This additive response change is planned
for the next minor release; no tool or argument was renamed or removed.

## Unreleased: schematic ownership conflicts (minor release)

Symbol-loading operations and ERC root detection now refuse unproven or ambiguous
ancestor project ownership with the existing `conflict` kind. Previously, some
of these cases silently inherited unrelated libraries or treated the schematic
as projectless. `error.paths` names the schematic directory and every candidate
root. Restore the saved hierarchy or separate the independent document from the
unrelated project before retrying. Loose schematics with no candidate project
and adjacent library-table authority remain supported. See
[Schematic project ownership](PROJECT_OWNERSHIP.md) for the behavior and limits.

## Unreleased: Rust Specctra export is the default

`export_specctra_dsn.native_bridge_mode` now defaults to `disable`, so an
omitted value always selects the Rust/IPC exporter. This keeps the default path
free of Python and SWIG and makes its KiCad 11 direction explicit.

KiCad 10 users who deliberately want the authenticated ActionPlugin bridge can
pass `prefer` (use the native export when available, otherwise Rust) or
`require` (refuse when the native bridge is unavailable). No tool or argument
was removed.

## Unreleased: JLCPCB CPL uses native pad-box midpoints

JLCPCB assembly packages now require the requested board open in KiCad with IPC
enabled. `Mid X`/`Mid Y` use the union of KiCad's native board-space pad boxes,
then apply the existing correction policy. Board exports share one stable live
snapshot without saving the editor. Missing pad geometry or concurrent edits
refuse export before creating output. Other manufacturers and no-assembly
exports are unchanged. Review legacy anchor-compensation offsets to avoid double
correction; see [coordinates and evidence](JLCPCB_CPL_CORRECTIONS.md#matching-and-coordinates).

## Unreleased: JLCPCB manufacturing files use vendor-ready names and schema

`export_manufacturing_package(fab_house="jlcpcb", include_assembly=true)` now
publishes `BOM-<project>.csv` and `CPL-<project>.csv` instead of `bom.csv` and
`positions.csv`. The CPL contains JLCPCB's documented `Designator`, `Mid X`,
`Mid Y`, `Layer`, and `Rotation` columns rather than KiCad's native position
headers. The existing `files_generated.type="pick_and_place"` discriminator is
unchanged.

JLCPCB assembly exports require `position_units="mm"`. Grouped BOM references
are individually enumerated and DNP parts are excluded from both the BOM and
CPL. A malformed CPL, compressed BOM range, or BOM/CPL designator mismatch
returns an incomplete/error result instead of an upload instruction. Generic
and other-fabricator exports retain the existing `bom.csv`/`positions.csv`
names, inclusion policy, and KiCad-native position schema.

JLCPCB CPL rotation and position corrections are now applied after KiCad's
native geometry export. The optional `jlcpcb_cpl_corrections_path` input points
to a versioned project JSON policy; exact designator overrides take precedence
over the first matching project footprint prefix, which takes precedence over
Konnect's independently verified built-in rules. See
[JLCPCB CPL corrections](JLCPCB_CPL_CORRECTIONS.md) for the policy schema.

The response adds `placement_orientation` at the top level and on the
`pick_and_place` artifact. It records policy provenance, each applied rule with
before/after values, and every unmatched footprint. Its status is always
`PREVIEW_REQUIRED` and `physical_validation` is always `false`: a structurally
complete package is not evidence that JLCPCB's selected component models are
physically aligned. Inspect every part in Component Placements before ordering.

## Unreleased: remove inputs that never affected an operation

The following optional inputs were advertised but never read by their handlers.
Keeping them would let a client believe a request was honoured when the result was
identical without it.

| Removed input | Migration |
|---|---|
| `import_sheet_pins.project_name` | Omit it. Importing hierarchical labels as sheet pins does not modify project-instance paths. |
| `refill_zones.zones` | Omit it. KiCad IPC refills every zone on the active board and exposes no per-net selector. |
| `run_drc.tests` | Omit it. `kicad-cli pcb drc` runs the complete configured ruleset. Configure rules/waivers in KiCad; `severity` and `limit` only filter Konnect's returned report. |
| `audit_decoupling.board` and `audit_decoupling.max_distance_mm` | Run `audit_decoupling(schematic)` for net-connectivity coverage, then use PCB placement/clearance inspection for physical capacitor distance. The audit never measured PCB distance. |
| `export_manufacturing_package.quantity` | Omit it from export. Manufacturing files are quantity-independent; pass `quantity` to `estimate_cost` for pricing context. |
| `validate_for_manufacturing.schematic` | Run the board validator without it. Use `check_bom_health(schematic)` for the separate schematic/BOM review. |
| `estimate_cost.schematic` | Omit it. The estimator counts placed board footprints, which are the components relevant to assembly pricing. |
| `move_connected.*` (all parameters) | The tool now refuses unconditionally: it never implemented the connected move and silently delegated to a plain symbol move while reporting connections preserved (#315). Use `move_schematic_component`, then re-route the affected nets. The parameters return when the wire-carrying move is actually built. |

These removals narrow the schema to behavior Konnect can verify. They do not change
the generated files or analysis because the removed values had no implementation.

## Unreleased: `flip_component` on an open board uses KiCad 10.0.6's native `FlipItems`

`flip_component` previously refused unconditionally whenever KiCad was
reachable, because the vendored IPC protocol had no footprint-flip command
(#604). KiCad 10.0.6 added a native `FlipItems` command, so a board that is
open live in KiCad **10.0.6 or newer** now flips through that command inside
one KiCad undo transaction — the same transform the GUI's **F** key performs,
including the footprint's 3D-model offset/rotation — and reports
`"source": "ipc"`. Konnect never saves the board on this path.

A reachable KiCad older than 10.0.6 (or any endpoint without the handler)
answers `AS_UNHANDLED`; Konnect reports this as a structured
`unsupported_capability` error naming the observed KiCad version and the
10.0.6 requirement, rather than falling back to editing the file. A mutation
that appears to succeed but whose fresh post-flip readback cannot confirm the
result returns a distinct `mutation_outcome_uncertain` error instead of either
success or a plain failure — inspect the board in KiCad and reconcile before
retrying.

The **closed-board** file fallback is unchanged and only reachable when no
live KiCad holds the named board at all: it keeps refusing any footprint whose
3D model carries a non-zero `offset.y`, `rotate.x`, or `rotate.y`, since
reproducing KiCad's own 3D-model flip transform for that path remains out of
scope. `flip_component`'s tool description and `BoardAccess` classification
changed from "requires a closed board" to live-preferred-with-fallback to
reflect this; existing closed-board callers are unaffected.

## Unreleased: `add_net` is idempotent on legacy boards

`add_net` now returns an existing legacy net's observed numeric ID without
writing when the requested name is already declared. Its JSON response adds a
`created` boolean so callers can distinguish a new insertion from an idempotent
no-op. New declarations use the board's newline convention, canonical tab
indentation, escaped S-expression text, and an ID one greater than the highest
observed top-level declaration.

KiCad 10 boards still refuse the operation before writing because they have no
top-level numeric net table. That refusal is now the structured
`unsupported_capability` kind. Create a KiCad 10 net by naming it on a pad or
copper item instead.

## Unreleased: `score_placement` discloses whether it scored a live or saved board (patch release)

`score_placement` always read the saved `.kicad_pcb` file, even when KiCad held
that exact board open live with unsaved moves or edits. A hard courtyard-overlap
introduced by a live `move_component` could be entirely absent from the response
with no error and no indication the answer was stale (#595).

The tool now prefers the exact board's live IPC snapshot (via `SaveDocumentToString`,
the same read-only mechanism `run_drc`'s `sync_live_board` uses) when KiCad has it
open, falling back to the saved file otherwise. Scoring policy and every existing
field are unchanged; the response adds `source`, either `"ipc"` or `"saved_file"`
(matching `run_drc`'s own source-disclosure convention), so a caller can tell
which board state was judged.

## Unreleased: `plan_convergent_placement`, a whole-board placement plan (minor release)

A new read-only tool in the `placement` toolset (Row CT,
[`CONVERGENT_PLACEMENT_TOOL_DESIGN.md`](CONVERGENT_PLACEMENT_TOOL_DESIGN.md)). For a
board open in KiCad it runs the placement bench's convergent search on a scratch copy:
KiCad's locked footprints stay, every other part may move and turn, the first three
candidates are routed with fastroute at `effort` (default `m`) and the winner is named
by the bench's gates and rank key. The response's `apply_with` holds the winner as
exact `set_component_placements` arguments; the tool applies nothing. Arguments:
`board` (required), `effort`, `fastroute_path`. The board must be the only one open
in KiCad. `status`: `planned`, `planned_with_gate_failures`, `no_candidate`,
`not_routed`. `planned_from` names the board state the plan is for (the live text's
SHA-256 and its count of tracks, arcs, vias and teardrop zones). No existing tool or field changed; the
`placement` toolset now lists 7 tools.
