What a repository declares, read as the base relations: a row for each
node and each edge, for each value of their properties, and for where each
is written.

What belongs here is everything that turns the files in a pile's home
into those rows:
the types the aux piles create, the properties they declare with the
values each may take, which node a link's reference names, and the line
and column a reader found each one at. Which nodes and edges
differ between the rows of two states belongs here too, since it is read
off the rows alone. A reader of each declaration file belongs here, and so
do the checks, which hold everything a reader found to the format, and
each value given for a declared property to that property's values,
before it is a row, and give doctor a finding for each thing that does
not check, and a warning for a key of its own that may be a declared
property misspelled. They also say which tables that declare a property
declared nothing, since each had a finding.
What makes a subtree a pile, where a pile's home is, which pile a path is
in and which pile holds which do not belong here: the rows are read off
them as they are found.
Neither does how a repository is read: the files are handed here with the
piles located among them. Nor does how a query is evaluated over the
rows, or how an answer is printed. Nothing here knows git, and nothing
here writes.

Read this pile to find out which rows a declaration becomes, and where
each row says it was written. Change it when what a repository may declare
changes, or when a reader is added for a declaration file.
