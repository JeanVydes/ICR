# Knowledge and uncertainty

ICR represents providers, models, commercial offerings, API surfaces, wire
contracts and operations as distinct concepts. A model name alone does not
identify a contract: different offerings or surfaces can expose different
capabilities and behavior.

Claims are scoped to the relevant entity, conditions and time. Unknown is not
the same as unsupported, false, absent or zero. Preserve uncertainty when
available evidence does not justify a stronger statement. Do not infer
compatibility from branding or a provider's broad compatibility statement.

Knowledge changes through proposals and Git revisions. An observation is
historical evidence; it does not overwrite prior knowledge automatically.

For the Chat Completions and Responses surfaces of OpenAI and SubQ, the
accepted generation routes are relative to the **service base path**. The
documented base ends in `/v1`; appending `responses` gives `/v1/responses`,
and appending `chat/completions` gives `/v1/chat/completions`. An ordinary URL
join against a base without its trailing slash would replace `v1` instead.
This refines how these four surfaces describe the evidenced request URLs; it
does not redefine other route claims or authorize requests to any endpoint.
