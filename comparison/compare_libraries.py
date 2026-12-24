# Import the reader of JSON - Purpose: Load the shipped vectors
import json
# Import the reader of system arguments - Purpose: Find the two folders
import sys
# Import the array library - Purpose: Both libraries take arrays
import numpy
# Import the table library - Purpose: Evidently takes series
import pandas
# Import the pandas internals module - Purpose: Evidently 0.7.23 imports a name that pandas 3 removed
import pandas.core.dtypes.common as pandas_common
# Conditional block: if the name is missing, then supply a stand-in - Purpose: Only unrelated data integrity tests use it
if not hasattr(pandas_common, "infer_dtype_from_object"):
    # Set the stand-in - Purpose: Let the import succeed
    pandas_common.infer_dtype_from_object = lambda value: value
# Import SciPy - Purpose: The first library compared
import scipy
# Import the SciPy statistics - Purpose: Its entropy function gives the Kullback-Leibler divergence
import scipy.stats
# Import the SciPy distances - Purpose: Its Jensen-Shannon and Chebyshev functions
import scipy.spatial.distance
# Import Evidently - Purpose: The drift library compared
import evidently
# Import the column kinds - Purpose: The vectors are categorical counts
from evidently.legacy.core import ColumnType
# Import the Evidently stability index - Purpose: Its own binning and zero filling
from evidently.legacy.calculations.stattests.psi import _psi
# Import the Evidently Jensen-Shannon function - Purpose: Its own convention
from evidently.legacy.calculations.stattests.jensenshannon import _jensenshannon
# Import the Evidently Kullback-Leibler function - Purpose: Its own convention
from evidently.legacy.calculations.stattests.kl_div import _kl_div


# Define a function called compare_libraries_scipy with a metric and two count arrays - Purpose: What SciPy returns when called with its defaults on raw counts
def compare_libraries_scipy(metric, reference, current):
    # Conditional block: if the metric is a Jensen-Shannon metric, then call the one SciPy function - Purpose: It returns a distance
    if metric.startswith("jensen_shannon"):
        # Return the distance - Purpose: Natural base by default
        return scipy.spatial.distance.jensenshannon(reference, current)
    # Conditional block: if the metric is the one-way divergence, then call entropy - Purpose: Current against reference
    if metric == "kullback_leibler_divergence":
        # Return the relative entropy - Purpose: Natural base
        return scipy.stats.entropy(current, reference)
    # Conditional block: if the metric is the stability index, then add the two directions - Purpose: SciPy has no index function
    if metric == "population_stability_index":
        # Return the sum of both directions - Purpose: The identity of the index
        return scipy.stats.entropy(current, reference) + scipy.stats.entropy(reference, current)
    # Return the largest share change - Purpose: The Chebyshev distance of the proportions
    return scipy.spatial.distance.chebyshev(reference / reference.sum(), current / current.sum())


# Define a function called compare_libraries_evidently with a metric and two series - Purpose: What Evidently computes with its defaults
def compare_libraries_evidently(metric, reference, current):
    # Choose the function by metric - Purpose: Evidently has three of these as threshold tests
    function = {"jensen_shannon_divergence": _jensenshannon, "jensen_shannon_distance": _jensenshannon, "kullback_leibler_divergence": _kl_div, "population_stability_index": _psi}.get(metric)
    # Return nothing when there is no function - Purpose: That vector is reported as not covered
    return None if function is None else function(reference, current, ColumnType.Categorical, 0.1)[0]


# Define a function called compare_libraries_write with a path and rows - Purpose: One results file for one library
def compare_libraries_write(path, rows):
    # Open the file - Purpose: Comma separated values
    with open(path, "w", encoding="utf-8") as handle:
        # Write the header - Purpose: The two required columns
        handle.write("vector_name,value\n")
        # Loop block: for each row, write it - Purpose: Full precision
        for name, value in rows:
            # Write the line - Purpose: One vector
            handle.write(f"{name},{float(value)!r}\n")


# Define a function called compare_libraries_main with the vectors path and the output folder - Purpose: Run both libraries over the histogram vectors
def compare_libraries_main(vectors_path, folder):
    # Load the vectors - Purpose: The shipped file
    with open(vectors_path, encoding="utf-8") as handle:
        # Parse it - Purpose: Plain JSON
        vectors = json.load(handle)["vectors"]
    # Create the two row lists - Purpose: Filled vector by vector
    scipy_rows, evidently_rows = [], []
    # Loop block: for each histogram vector, call both libraries - Purpose: Sample vectors depend on binning and are left out
    for vector in (item for item in vectors if item["input_kind"] == "histogram_counts"):
        # Read the counts - Purpose: Arrays for SciPy
        reference, current = (numpy.array(vector[side], dtype=float) for side in ("reference_counts", "current_counts"))
        # Keep the SciPy answer - Purpose: One row
        scipy_rows.append((vector["vector_name"], compare_libraries_scipy(vector["metric_name"], reference, current)))
        # Rebuild the raw categories - Purpose: Evidently counts values itself
        series = [pandas.Series(numpy.repeat(vector["category_names"], vector[side])) for side in ("reference_counts", "current_counts")]
        # Call Evidently - Purpose: May have no function for the metric
        value = compare_libraries_evidently(vector["metric_name"], *series)
        # Conditional block: if there is an answer, then keep it - Purpose: Otherwise it stays not covered
        if value is not None:
            # Keep the row - Purpose: One vector
            evidently_rows.append((vector["vector_name"], value))
    # Write the SciPy file - Purpose: For the check command
    compare_libraries_write(f"{folder}/scipy_{scipy.__version__.replace('.', '_')}.csv", scipy_rows)
    # Write the Evidently file - Purpose: For the check command
    compare_libraries_write(f"{folder}/evidently_{evidently.__version__.replace('.', '_')}.csv", evidently_rows)


# Run with the given paths - Purpose: Command line use
compare_libraries_main(sys.argv[1], sys.argv[2])
