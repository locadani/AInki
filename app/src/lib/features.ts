/** The microphone on the add screen. Off while the speech model is not chosen:
 * the server is ready for voice, but no speech test gave a result good enough
 * (see docs/ai-trials.md). To bring voice back, set this to true, set
 * AI_SPEECH_MODEL, and add the model's price to config/prices.toml. */
export const VOICE = false;
