-- What an admin wants the AI to know when a card is made for one learning language.
create table language_instructions (
    language text primary key references languages (code),
    body     text not null
);

-- The prompt in use gets the place they go, where it had the rules for German. A
-- prompt in which those were changed is left alone: they are then added at its end.
insert into prompts (body)
select replace(body, german.rules, '{{language_instructions}}')
from (select replace(body, E'\r', '') as body from prompts order by uploaded_at desc limit 1) latest,
     (select $rules$WHEN LEARNING GERMAN
Nouns: give the article and the plural in the explanation.
Verbs: call a verb irregular only if its stem changes, and then give its irregular forms. Show whether the verb is separable in the explanation. Also give the preposition the verb needs (nach, zu, bis, ...) and whether it takes Dativ or Akkusativ. If it needs no preposition, give the case of its object.$rules$ as rules) german
where strpos(latest.body, german.rules) > 0;
