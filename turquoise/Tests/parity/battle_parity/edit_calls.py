"""!Every edit function compared."""
from __future__ import annotations

from . import (bench_form, bench_table, combine_table, content_table, growth_table, nursery_table, rules_table,
               save_table, scripts_table, views_table)
from .edit_table import BATTLE, CATEGORIES, CHART, PIPELINES, STAGES, STATS
from .logic_table import LOGIC
from .record_table import PROGRESSION, RECORD, RESOURCES, TURN

CALLS = [c for c in (*BATTLE, *CHART, *CATEGORIES, *STATS, *STAGES, *PIPELINES, *LOGIC, *RECORD, *PROGRESSION,
                     *RESOURCES,
                     *TURN, *rules_table.CALLS, *content_table.CALLS, *growth_table.CALLS, *bench_table.CALLS,
                     *bench_form.CALLS,
                     *combine_table.CALLS,
                     *nursery_table.CALLS, *save_table.CALLS, *scripts_table.CALLS, *views_table.CALLS)
         for _ in range(c.weight)]
