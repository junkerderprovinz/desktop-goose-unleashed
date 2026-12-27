// Runs before the page does. The settings lie in a file of the program, and the page finds them where it always did.
if (!sessionStorage.getItem('goose-linked')) {
  sessionStorage.setItem('goose-linked', 'yes');
  localStorage.setItem('goose-settings', JSON.stringify(SETTINGS));
}
// WebKit does not know which page a script like this one belongs to, so it needs the whole address.
import(new URL('/link.js', location));
