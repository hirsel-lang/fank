#!/bin/bash
# The pipeline corpus laws (docs/SPEC.md §8.2), through the evaluation the `Repo` Place runs.
#
# `forge_never_reaches_a_pipeline`
#   bug: a pipeline that reads event text (a ref name, a title, an author, a changed path), or
#     turns the name of one into a String, is accepted, so outside text reaches an argv; or the
#     host puts such a text in the event it sends.
#   oracle: the data shape of §2.3. pipelines/refused_*.hirsel each name on their first line the
#     rule the checker must refuse them under, and the corpus program searches the encoded event
#     for the texts of the corpus event.
# `declared_patterns_are_answered_by_the_host`
#   bug: a pipeline's `holds` is answered from the wrong text, always true or always false, or
#     the plan of the declaration pass is kept.
#   oracle: pipelines/accepted*.hirsel name the steps their plan has for the corpus event,
#     worked out by hand from the patterns and that event (evaluator/corpus/corpus.hirsel).
# `an_over_limit_pipeline_is_stopped`
#   bug: a pipeline that loops, allocates without bound or fails returns a plan, or takes the
#     Place down, instead of ending its run with the stop.
#   oracle: pipelines/stopped_*.hirsel name the canonical stop of §2.2 step 3.
set -euo pipefail

hirsel=${HIRSEL:-hirsel}
cd "$(dirname "$0")/.."
exec "$hirsel" run evaluator/corpus --locked
