import time
import os
import json
import csv
import pandas as pd
import openai
from tqdm import tqdm
import codecs
from contextlib import closing

# ============================================================
# Which language model: the environment variable GRETA_LLM.
#   mistral  Mistral's cloud, the default. It needs a plan with API usage, and api_key.txt in this folder.
#   local    a local Ollama server
#   groq     Groq's cloud, free for a small number of requests. It needs api_key.txt in the folder ../Groq.
#            What is said goes to the USA: think of that before a participant talks to it.
# ============================================================
SERVICES = ("mistral", "local", "groq")
SERVICE = os.environ.get("GRETA_LLM") or "mistral"
if SERVICE not in SERVICES:
    raise SystemExit(f"GRETA_LLM is {SERVICE!r}: it can be {', '.join(SERVICES)}")
LOCAL_MODE = SERVICE == "local"

LOCAL_BASE_URL = "http://localhost:11434/v1"
LOCAL_MODEL = "mistral-nemo"
ONLINE_MODEL = "ministral-8b-2512"
GROQ_BASE_URL = "https://api.groq.com/openai/v1"
# Two models, since the free limit (8000 tokens a minute in December 2026) counts for each alone: the question for the
# intent and the one for her answer together are already more than that.
GROQ_MODEL = "openai/gpt-oss-120b"
GROQ_INTENT_MODEL = "openai/gpt-oss-20b"

def read_key(folder):
    with open(os.path.join(folder, 'api_key.txt'), 'r', encoding='utf-8-sig') as f:
        return f.read().strip()

here = os.path.dirname(os.path.abspath(__file__))
more = None  # what goes into each request beside the model and the messages
if SERVICE == "mistral":
    from mistralai.client import Mistral
    MISTRAL_API_KEY = read_key(here)
    model = intent_model = ONLINE_MODEL
else:
    from openai import OpenAI
    if LOCAL_MODE:
        base_url, key = LOCAL_BASE_URL, "ollama"
        model = intent_model = LOCAL_MODEL
    else:
        base_url, key = GROQ_BASE_URL, read_key(os.path.join(os.path.dirname(here), "Groq"))
        model, intent_model = GROQ_MODEL, GROQ_INTENT_MODEL
        more = {"reasoning_effort": "low", "include_reasoning": False}  # these models think before the first word

def new_client():
    """The language model's service."""
    if SERVICE == "mistral":
        return Mistral(api_key=MISTRAL_API_KEY, server_url="https://api.mistral.ai")
    return OpenAI(base_url=base_url, api_key=key)

def whole_answer(client, messages, model=model):
    if SERVICE == "mistral":
        response = client.chat.complete(model=model, messages=messages)
    else:
        response = client.chat.completions.create(model=model, messages=messages, extra_body=more)
    return response.choices[0].message.content

def answer_in_pieces(client, messages, model=model):
    """The request goes out at once. Closing the generator that comes back ends it."""
    if SERVICE == "mistral":
        response = client.chat.stream(model=model, messages=messages)
    else:
        response = client.chat.completions.create(model=model, messages=messages, stream=True, extra_body=more)
    def pieces():
        with response:
            for event in response:
                chunk = event.data if SERVICE == "mistral" else event
                if chunk.choices and chunk.choices[0].delta.content:
                    yield chunk.choices[0].delta.content
    return pieces()

def read_prompt_csv(role):
  if role == 'therapist':

     filename = 'prompts/therapist_prompts.csv'
  if role == 'client':
      filename = 'prompts/client_prompts.csv'
  if role == 'client_fr':
      filename = 'prompts/client_prompts_fr.csv'
  if role == 'therapist_fr':
      filename = 'prompts/therapist_fr_prompts.csv'
  df = pd.read_csv(os.path.join(os.path.dirname(__file__), filename))
  intent_detail_list = []
  for index, row in df.iterrows():
      positive_examples = [row['positive example 1'],row['positive example 2'], row['positive example 3'], row['positive example 4'], row['positive example 5']]

      intent_detail_list.append({'intent': row['intent'].strip(),'definition': row['definition'],'positive_examples': positive_examples})
  return intent_detail_list

def get_completion_from_messages_local(messages, temperature=0.7):
    answer = whole_answer(new_client(), messages, intent_model)
    answer = answer.replace('\n', ' ')
    answer = answer.replace('[', ' ')
    answer = answer.replace(']', ' ')

    return answer

def stream_from_messages_local(messages):
    """The same answer piece by piece. Closing this generator ends the request."""
    with closing(answer_in_pieces(new_client(), messages, intent_model)) as pieces:
        for piece in pieces:
            yield piece.replace('\n', ' ').replace('[', ' ').replace(']', ' ')

def create_message_client(intent_detail_list, utterance, context,language="EN"):


    intent_definition_list = []
    intent_example_list = []
    if language=="EN":
        for intent_detail in intent_detail_list:
            intent_text = intent_detail['intent']
            definition_text = intent_detail['definition'].replace("\\", "")
            positive_example_list = intent_detail['positive_examples']


            for ex in positive_example_list:
                if len(ex)>3:
                    intent_example_list.append(f"{ex}\n Category: {intent_text}")
            intent_definition_list.append(f' {intent_text}: {definition_text} ')
        intent_definition = ";\n".join(intent_definition_list)
        exemples = ";\n".join(intent_example_list)
        system_prompt_template = f""" You are a virtual therapist. Your task is to assess patient's intent and categorize patient's utterance after <<<>>> \
                                   into one of the following predefined categories:\n {intent_definition}\
                                     If the text doesn't fit into any of the above categories, classify it as: \n unknown\
                                     You will not invent new categories. \
                                     If multiple categories apply, list all of them.\
                                     You will only respond with the category. Do not provide explanations or notes.\
                                     ####
                                       Here are some examples:\n {exemples}
                                     ####

                                     <<<
                                       Context : {context}
                                       Patient's utterance: {utterance}
                                     >>>
                                     """
        messages = [{"role": "user", "content": system_prompt_template}]
    else:
        for intent_detail in intent_detail_list:
            intent_text = intent_detail['intent']
            definition_text = intent_detail['definition'].replace("\\", "")
            positive_example_list = intent_detail['positive_examples']


            for ex in positive_example_list:
                if len(ex)>3:
                    intent_example_list.append(f"{ex}\n Categorie: {intent_text}")
            intent_definition_list.append(f' {intent_text}: {definition_text} ')
        intent_definition = ";\n".join(intent_definition_list)
        exemples = ";\n".join(intent_example_list)
        system_prompt_template = f""" Vous êtes un thérapeute virtuel. Votre tâche consiste à évaluer l'intention du patient et à classer l'énoncé du patient après <<<>>> \
                                   dans l'une des catégories prédéfinies suivantes:\n {intent_definition}\
                                     Si le texte n'entre dans aucune des catégories ci-dessus, classez-le dans la catégorie : \n inconnu\
                                     Vous n'inventerez pas de nouvelles catégories. \
                                     Si plusieurs catégories s'appliquent, énumérez-les toutes.\
                                     Vous ne devez répondre qu'en indiquant la catégorie. Ne fournissez pas d'explications ou de notes.\
                                     ####
                                       Voici quelques exemples:\n {exemples}
                                     ####

                                     <<<
                                       Contexte : {context}
                                       Énoncé du patient : {utterance}
                                     >>>
                                     """
        messages = [{"role": "user", "content": system_prompt_template}]
    return messages

def create_message_therapist(intent_detail_list, utterance, context):

    intent_definition_list = []
    intent_example_list = []
    for intent_detail in intent_detail_list:
        intent_text = intent_detail['intent']
        definition_text = intent_detail['definition'].replace("\\", "")
        positive_example_list = intent_detail['positive_examples']
        for ex in positive_example_list:
            try:
                if len(ex) > 3:
                    intent_example_list.append(f"{ex}\n Category: {intent_text}")
            except:
                pass
        intent_definition_list.append(f' {intent_text}: {definition_text} ')
        intent_definition = ";\n".join(intent_definition_list)
    exemples = ";\n".join(intent_example_list)
    system_prompt_template = f""" You are a virtual therapist. Your task is to assess therapist's intent and categorize therapist's utterance after the context \
                                    into one of the following predefined categories:\n {intent_definition}\
                                      Only if the text doesn't fit into any of the above categories, classify it as: \n unknown\
                                      You will not invent new categories. \
                                      A category can only apply to a portion of the text.\
                                      If multiple categories apply, list all of them.\
                                      You will only respond with the categories. Do not provide explanations or notes.\
                                       ####
                                       Here are some examples:\n {exemples}
                                     ####

                                     <<<
                                       Context : {context}
                                       Therapist's utterance: {utterance}
                                     >>>
                                     """

    messages = [{"role": "user", "content": system_prompt_template}]

    return messages

