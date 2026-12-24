import argparse
from contextlib import closing

from clear_intent import clear_intent
from utils_mistral_online import *

intent_detail_list_en = read_prompt_csv('client')
intent_detail_list_fr = read_prompt_csv('client_fr')
# export API key to environment variable
def get_client_intent(utterance,context,language="EN",stop_when_clear=False):
	"""The category of the patient's utterance, in the model's words. `stop_when_clear`: as soon as it can only be one of
	the categories, and then only that one, also when the model would have named a second."""
	utterance = utterance.strip()
	context = context.strip()
	if language=="EN":
		messages = create_message_client(intent_detail_list_en, utterance,context,language)
	else:
		messages = create_message_client(intent_detail_list_fr, utterance,context,language)
	if stop_when_clear:
		intents = intent_detail_list_en if language=="EN" else intent_detail_list_fr
		categories = [detail['intent'] for detail in intents] + ["unknown" if language=="EN" else "inconnu"]
		with closing(stream_from_messages_local(messages)) as pieces:
			return clear_intent(pieces, categories)
	response = get_completion_from_messages_local(messages, temperature=0.7)


	return response


