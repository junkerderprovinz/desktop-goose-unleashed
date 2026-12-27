/** Draws a picture anew, once for each `fit`. That one gets both sides and says how far they shrink. */
export async function redraw(file, ...fits) {
  const picture = new Image();
  picture.src = URL.createObjectURL(file);
  try {
    await picture.decode();
    const { naturalWidth, naturalHeight } = picture;
    return fits.map((fit) => {
      const shrink = Math.min(1, fit(naturalWidth, naturalHeight));
      // Older WebKits have no OffscreenCanvas.
      const canvas = document.createElement('canvas');
      canvas.width = Math.max(1, naturalWidth * shrink);
      canvas.height = Math.max(1, naturalHeight * shrink);
      const context = canvas.getContext('2d');
      context.imageSmoothingQuality = 'high';
      context.drawImage(picture, 0, 0, canvas.width, canvas.height);
      return canvas;
    });
  } finally {
    URL.revokeObjectURL(picture.src);
  }
}
