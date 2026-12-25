export const decoder = async (nom) => {
  try {
    const b = await new OfflineAudioContext(1, 1, 32000).decodeAudioData(await (await fetch(nom)).arrayBuffer());
    return `${b.duration.toFixed(2)} s à ${b.sampleRate} Hz, volume ${Math.max(...b.getChannelData(0).slice(8000, 16000)).toFixed(2)}`;
  } catch (e) { return 'REFUSÉ, ' + e.name; }
};
