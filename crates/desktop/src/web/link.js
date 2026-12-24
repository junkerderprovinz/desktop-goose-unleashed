// Runs before the page does. The settings lie in a file of the program, and the page finds them where it always did.
if (!sessionStorage.getItem('goose-linked')) {
  sessionStorage.setItem('goose-linked', 'yes');
  localStorage.setItem('goose-settings', JSON.stringify(SETTINGS));
}
import('/link.js');
