# Check what learners can do one week later

Use anonymous codes. Keep the roster, assignments and scores outside the repository. The site does not send results to this tool.

## Assign the groups

Save the course versions before the trial. Give the baseline group the earlier lessons. Give the new group the same time with the revised lessons. Use the same case pages for both groups. Do not include either set of test answers in the practice material.

Give each learner a code such as `P001`. Save a JSON array of codes in `codes.json`. Run the assignment once. Keep the file for the second session.

```sh
node tools/study-trial.mjs assign codes.json > groups.json
```

## Score the first session

Use the same order, time limits and prompts for both groups. Start the timer when you give the problem. Stop it when the learner commits to a choice and gives a reason. Ask which assumption could change the answer. Record the first response before you give feedback.

| Case | Decision to score | Evidence for the reason |
| --- | --- | --- |
| choose-a-checkpoint | Choose the run under both old-task limits. | Compare scores after the same tuning and check the budget and test overlap. |
| check-a-reasoning-gain | Choose a model for each serving rule. | Count first, possible and selected successes separately. |
| find-the-lamp | Name the lamp or withhold the answer. | Check the entire time interval and both clips in each pair. |
| test-a-model-router | Choose a rule within budget. | Account for selection probabilities and identify missing actions. |
| recover-a-training-job | Decide when to start, stop or retry the job. | Trace the request ID, revision, quota and worker state. |

Score the choice and the reason separately. Use the worked answer to check the calculation or trace. A correct guess can earn the decision point alone. Keep a separate count of missed skills, such as restart state or clock error.

## Repeat after seven days

After the first scored round, each case page gives the learner a new problem after seven days. Use the same device or account. For a paper test, print the second problem separately. Cover the worked answer until the learner responds. Use the same scoring rules.

Record one row per attempt in a JSON array. Use day 0 for the first session and day 7 for the second. Omit missed attempts.

```json
[
  {"code":"P001","case":"find-the-lamp","day":0,"decision":true,"reason":false,"seconds":145},
  {"code":"P001","case":"find-the-lamp","day":7,"decision":true,"reason":true,"seconds":110}
]
```

```sh
node tools/study-trial.mjs report groups.json scores.json > report.json
```

Check missing and partial follow-ups first. Compare decision rates, reason rates and median seconds for each case. The difference is the new group minus the baseline group. A null value means there were too few observations to calculate the result. The combined rates count recorded case attempts. They do not measure the number of independent learners.

Review cases where decisions improved and reasons did not. Repeat with new examples before changing the required path. For a separate platform path, first check whether another team can create, recover and remove a service without help.
