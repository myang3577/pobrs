/** The element id of option `index` of the gem list `listId`. */
function optionId(listId: string, index: number): string {
  return `${listId}-${index}`;
}

export { optionId };
